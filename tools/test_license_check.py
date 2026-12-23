import unittest
from license_check import check_ffmpeg, check_manifest, license_for, FEATURES

class PolicyTests(unittest.TestCase):
    def test_unapproved_or_missing(self):
        for expr in ("Proprietary", "MIT OR LicenseRef-Unknown", "GPL-2.0-only", None):
            with self.subTest(expr=expr), self.assertRaises(ValueError):
                license_for("sample", expr)

    def test_dual_license(self):
        self.assertEqual(license_for("sample","MIT/Apache-2.0"), "MIT OR Apache-2.0")

    def test_nonfree_and_missing_flags(self):
        data = "#define CONFIG_GPL 1\n#define CONFIG_LIBX264 1\n#define CONFIG_NVENC 1\n"
        check_ffmpeg(data+"#define CONFIG_NONFREE 0")
        for value in ("", "#define CONFIG_NONFREE 1"):
            with self.assertRaises(ValueError):
                check_ffmpeg(data+value)

    def test_unreviewed_native(self):
        dep = {"name":"ffmpeg","features":list(FEATURES),"default-features":False}
        check_manifest({"dependencies":[dep]})
        dep["features"].append("nonfree")
        with self.assertRaises(ValueError):
            check_manifest({"dependencies":[dep]})

if __name__ == "__main__":
    unittest.main()
