import importlib.util
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


spec = importlib.util.spec_from_file_location("installer", Path(__file__).resolve().parents[1] / "install.py")
installer = importlib.util.module_from_spec(spec)
spec.loader.exec_module(installer)


class InstallTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.source = self.root / "source"
        binary = self.source / "target/release/lunette"
        binary.parent.mkdir(parents=True)
        binary.write_text("#!/bin/sh\nprintf ready")
        binary.chmod(0o755)
        (self.source / "assets").mkdir()
        (self.source / "assets/mimi.svg").write_text('<svg xmlns="http://www.w3.org/2000/svg"/>')
        self.data = self.root / 'data space $cash `tick` "quote" %percent \\slash'

    def test_install_and_update(self):
        launcher = installer.install(self.source, self.data)
        installer.install(self.source, self.data)
        self.assertIn("Terminal=false", launcher.read_text())
        if shutil.which("desktop-file-validate"):
            subprocess.run(["desktop-file-validate", str(launcher)], check=True)
        shutil.rmtree(self.source)
        result = subprocess.check_output([str(self.data / "lunette/lunette")], text=True)
        self.assertEqual(result, "ready")

    def test_missing_build_writes_nothing(self):
        (self.source / "target/release/lunette").unlink()
        with self.assertRaises(ValueError):
            installer.install(self.source, self.data)
        self.assertFalse(self.data.exists())

    def test_preserve_unmanaged_directory(self):
        (self.data / "lunette").mkdir(parents=True)
        with self.assertRaises(ValueError):
            installer.install(self.source, self.data)

    def test_exec_escaping(self):
        self.assertEqual(installer.desktop_exec('/tmp/a $b%/lunette'), '"/tmp/a \\\\$b%%/lunette"')
        with self.assertRaises(ValueError):
            installer.desktop_exec("/tmp/a=b/lunette")


if __name__ == "__main__":
    unittest.main()
