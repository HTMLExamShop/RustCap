#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/opt.h>
#include <libswscale/swscale.h>
#include <stdlib.h>

typedef struct {
  AVFormatContext *out;
  AVCodecContext *v, *a;
  AVStream *vs, *as;
  AVFrame *frame, *audio;
  AVPacket *pkt;
  struct SwsContext *scale;
  int stride, src_h;
} Media;

void dispose(Media *m) {
  if (!m)
    return;
  if (m->out) {
    avio_closep(&m->out->pb);
    avformat_free_context(m->out);
  }
  avcodec_free_context(&m->v);
  avcodec_free_context(&m->a);
  av_frame_free(&m->frame);
  av_frame_free(&m->audio);
  av_packet_free(&m->pkt);
  sws_freeContext(m->scale);
  free(m);
}
static int stream(Media *m, AVCodecContext *c, AVStream **s) {
  *s = avformat_new_stream(m->out, NULL);
  if (!*s)
    return -1;
  (*s)->time_base = c->time_base;
  return avcodec_parameters_from_context((*s)->codecpar, c);
}
Media *begin_mp4(const char *path, int w, int h, int ow, int oh, int fps, int q,
                 int gpu, int audio, int audio_only) {
  Media *m = calloc(1, sizeof(Media));
  if (!m)
    return NULL;
  if (avformat_alloc_output_context2(&m->out, NULL, audio_only ? "ipod" : "mp4", path) < 0)
    goto fail;
  m->pkt = av_packet_alloc();
  if (!m->pkt || (audio_only && !audio))
    goto fail;
  if (!audio_only) {
    m->frame = av_frame_alloc();
    if (!m->frame)
      goto fail;
    for (int i = gpu; i >= 0; i--) {
      const AVCodec *codec =
          avcodec_find_encoder_by_name(i ? "h264_nvenc" : "libx264");
      if (!codec)
        continue;
      AVCodecContext *v = m->v = avcodec_alloc_context3(codec);
      if (!v)
        goto fail;
      v->width = ow;
      v->height = oh;
      v->pix_fmt = AV_PIX_FMT_YUV420P;
      v->time_base = (AVRational){1, 90000};
      v->framerate = (AVRational){fps, 1};
      v->gop_size = fps * 2;
      v->max_b_frames = 0;
      v->flags |= AV_CODEC_FLAG_GLOBAL_HEADER;
      if (i) {
        av_opt_set(v->priv_data, "rc", "constqp", 0);
        av_opt_set_int(v->priv_data, "qp", q, 0);
      } else {
        av_opt_set(v->priv_data, "preset", "veryfast", 0);
        av_opt_set(v->priv_data, "tune", "zerolatency", 0);
        av_opt_set_double(v->priv_data, "crf", q, 0);
      }
      if (avcodec_open2(v, codec, NULL) >= 0)
        break;
      avcodec_free_context(&m->v);
    }
    if (!m->v || stream(m, m->v, &m->vs) < 0)
      goto fail;
    m->vs->avg_frame_rate = m->v->framerate;
    av_dict_set(&m->vs->metadata, "handler_name", m->v->codec->name, 0);
    m->stride = w * 4;
    m->src_h = h;
    m->scale = sws_getContext(w, h, AV_PIX_FMT_BGRA, ow, oh, AV_PIX_FMT_YUV420P,
                              SWS_BILINEAR, NULL, NULL, NULL);
    m->frame->width = ow;
    m->frame->height = oh;
    m->frame->format = AV_PIX_FMT_YUV420P;
    if (!m->scale || av_frame_get_buffer(m->frame, 32) < 0)
      goto fail;
  }
  if (audio) {
    const AVCodec *ac = avcodec_find_encoder_by_name("aac");
    if (!ac)
      goto fail;
    AVCodecContext *a = m->a = avcodec_alloc_context3(ac);
    AVFrame *f = m->audio = av_frame_alloc();
    if (!a || !f)
      goto fail;
    a->sample_rate = 48000;
    a->sample_fmt = AV_SAMPLE_FMT_FLTP;
    a->bit_rate = 160000;
    a->time_base = (AVRational){1, 48000};
    a->flags |= AV_CODEC_FLAG_GLOBAL_HEADER;
    av_channel_layout_default(&a->ch_layout, 2);
    if (avcodec_open2(a, ac, NULL) < 0 || a->frame_size != 1024 ||
        stream(m, a, &m->as) < 0)
      goto fail;
    f->format = a->sample_fmt;
    f->sample_rate = 48000;
    f->nb_samples = 1024;
    av_channel_layout_default(&f->ch_layout, 2);
    if (av_frame_get_buffer(f, 0) < 0)
      goto fail;
  }
  if (avio_open(&m->out->pb, path, AVIO_FLAG_WRITE) < 0 ||
      avformat_write_header(m->out, NULL) < 0)
    goto fail;
  return m;
fail:
  dispose(m);
  return NULL;
}
static int push(Media *m, AVCodecContext *c, AVStream *s, AVFrame *f) {
  int r = avcodec_send_frame(c, f);
  if (r < 0)
    return r;
  while ((r = avcodec_receive_packet(c, m->pkt)) >= 0) {
    m->pkt->stream_index = s->index;
    av_packet_rescale_ts(m->pkt, c->time_base, s->time_base);
    if ((r = av_interleaved_write_frame(m->out, m->pkt)) < 0)
      return r;
  }
  return r == AVERROR(EAGAIN) || r == AVERROR_EOF ? 0 : r;
}
int video(Media *m, const unsigned char *data, int64_t pts) {
  if (av_frame_make_writable(m->frame) < 0)
    return -1;
  const uint8_t *src[4] = {data};
  int strides[4] = {m->stride};
  if (sws_scale(m->scale, src, strides, 0, m->src_h, m->frame->data,
                m->frame->linesize) <= 0)
    return -1;
  m->frame->pts = pts;
  return push(m, m->v, m->vs, m->frame);
}
int sound(Media *m, const float *data, int64_t pts) {
  AVFrame *f = m->audio;
  if (av_frame_make_writable(f) < 0)
    return -1;
  for (int i = 0; i < 1024; i++)
    for (int j = 0; j < 2; j++)
      ((float *)f->data[j])[i] = data[i * 2 + j];
  f->pts = pts;
  return push(m, m->a, m->as, f);
}
int end_mp4(Media *m) {
  int r = m->v ? push(m, m->v, m->vs, NULL) : 0;
  if (m->a && push(m, m->a, m->as, NULL) < 0)
    r = -1;
  if (av_write_trailer(m->out) < 0 || avio_closep(&m->out->pb) < 0)
    r = -1;
  dispose(m);
  return r;
}

