"""Run from the project root with fonttools and uharfbuzz to rebuild the UI font."""
from pathlib import Path
import urllib.request

import uharfbuzz as hb
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

assets = Path('design')
src = Path('src')
fonts = {}
for name in ('Arabic','Devanagari','Bengali'):
    path = Path('target') / (name+'.ttf')
    if not path.exists():
        url = 'https://raw.githubusercontent.com/google/fonts/main/ofl/notosans'+name.lower()+'/'
        urllib.request.urlretrieve(url+'NotoSans'+name+'%5Bwdth,wght%5D.ttf', path)
        urllib.request.urlretrieve(url+'OFL.txt', assets/(name+'-OFL.txt'))
    fonts[name] = hb.Font(hb.Face(path.read_bytes())), TTFont(path)

glyphs = {'.notdef': TTGlyphPen(None).glyph()}
metrics = {'.notdef': (500,0)}
words = {}
def shape(word, script):
    if word.isascii():
        return word
    if word in words:
        return words[word]
    font, tt = fonts[script]
    buf = hb.Buffer()
    buf.add_str(word)
    buf.guess_segment_properties()
    hb.shape(font, buf)
    pen = TTGlyphPen(None)
    x = 0
    scale = 1000/font.face.upem
    for info,pos in zip(buf.glyph_infos,buf.glyph_positions):
        assert info.codepoint, word
        glyph = tt.getGlyphSet()[tt.getGlyphName(info.codepoint)]
        from fontTools.pens.recordingPen import DecomposingRecordingPen
        parts = DecomposingRecordingPen(tt.getGlyphSet())
        glyph.draw(parts)
        parts.replay(TransformPen(pen,(scale,0,0,scale,(x+pos.x_offset)*scale,pos.y_offset*scale)))
        x += pos.x_advance
    char = chr(0xe000+len(words))
    key = 'word'+str(len(words))
    words[word] = char
    glyphs[key] = pen.glyph()
    metrics[key] = (round(x*scale),min(glyphs[key].coordinates)[0])
    return char

rows = []
for row in (src/'languages.txt').read_text(encoding='utf-8').splitlines():
    fields = row.split('|')
    assert len(fields)==10, row
    for i,script in [(2,'Devanagari'),(4,'Arabic'),(6,'Bengali'),(9,'Arabic')]:
        tokens = fields[i].split()
        if script=='Arabic':
            tokens.reverse()
        fields[i]=' '.join(shape(w,script) for w in tokens)
    rows.append('|'.join(fields))
(src/'display.txt').write_text('\n'.join(rows), encoding='utf-8')
fb=FontBuilder(1000,isTTF=True)
fb.setupGlyphOrder(list(glyphs))
fb.setupCharacterMap({ord(c):'word'+str(i) for i,c in enumerate(words.values())})
fb.setupGlyf(glyphs)
fb.setupHorizontalMetrics(metrics)
fb.setupHorizontalHeader(ascent=960,descent=-440)
fb.setupNameTable({'familyName':'RustCap Labels','styleName':'Regular','licenseDescription':'SIL Open Font License 1.1. '+ ' '.join((assets/(n+'-OFL.txt')).read_text(encoding='utf-8') for n in fonts)})
fb.setupOS2(sTypoAscender=960,sTypoDescender=-440,usWinAscent=1300,usWinDescent=700)
fb.setupPost()
fb.save(assets/'Labels.ttf')

