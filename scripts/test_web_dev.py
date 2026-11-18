import os
from pathlib import Path
import pty
import queue
import select
import tempfile
import threading
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from web_dev import Session


@unittest.skipUnless(hasattr(select, "kqueue"), "HAL392 uses kqueue")
class ForegroundBuildTests(unittest.TestCase):
    def test_only_complete_terminal_commands_queue_serial_builds(self):
        with tempfile.TemporaryDirectory() as output:
            session = Session(SimpleNamespace(output=Path(output)))
            attempts = queue.Queue()
            release = threading.Event()
            master, stdin = pty.openpty()
            reader = threading.Thread(target=session.read_commands, args=(stdin,))

            def build(epoch):
                attempts.put(epoch)
                release.wait(5)

            with patch.object(session, "build", side_effect=build):
                try:
                    reader.start()
                    session.worker.start()
                    session.invalidated()
                    os.write(master, b"rebuild\nbuild")
                    with self.assertRaises(queue.Empty):
                        attempts.get(timeout=0.15)

                    os.write(master, b"\n")
                    self.assertEqual(attempts.get(timeout=5), 1)

                    session.request_build()
                    session.request_build()
                    session.invalidated()
                    with self.assertRaises(queue.Empty):
                        attempts.get(timeout=0.15)

                    release.set()
                    self.assertEqual(attempts.get(timeout=5), 2)
                    with self.assertRaises(queue.Empty):
                        attempts.get(timeout=0.15)
                finally:
                    release.set()
                    session.request_stop()
                    reader.join()
                    session.close()
                    os.close(master)
                    os.close(stdin)
