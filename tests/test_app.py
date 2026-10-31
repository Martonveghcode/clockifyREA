import json
import tempfile
import unittest
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import app


class LocalAppTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        work = Path(__file__).resolve().parents[1] / 'work'
        work.mkdir(exist_ok=True)
        cls.temp = tempfile.TemporaryDirectory(dir=work)
        cls.server = app.start_server(0, Path(cls.temp.name) / 'data.sqlite3',
                                      Path(__file__).resolve().parents[1] / 'projects.seed.json')
        cls.url = f'http://127.0.0.1:{cls.server.server_address[1]}'

    @classmethod
    def tearDownClass(cls):
        cls.server.shutdown()
        cls.server.server_close()
        cls.temp.cleanup()

    def call(self, path, method='GET', payload=None, origin=None):
        headers = {'Host': f'127.0.0.1:{self.server.server_address[1]}'}
        data = None
        if method != 'GET':
            headers.update({'Content-Type': 'application/json', 'X-Clockify-Local': '1'})
            data = json.dumps(payload or {}).encode()
        if origin:
            headers['Origin'] = origin
        req = Request(self.url + path, data=data, method=method, headers=headers)
        try:
            with urlopen(req, timeout=5) as response:
                return response.status, json.load(response)
        except HTTPError as exc:
            with exc:
                return exc.code, json.load(exc)

    def test_seed_and_timer_lifecycle(self):
        status, state = self.call('/api/state')
        self.assertEqual(status, 200)
        self.assertEqual(len(state['projects']), 18)
        self.assertFalse(state['entries'])
        pid = state['projects'][0]['id']
        _, started = self.call('/api/timer/start', 'POST', {'description': 'Study', 'project_id': pid})
        _, state = self.call('/api/state')
        active = next(e for e in state['entries'] if e['id'] == started['id'])
        self.assertIsNone(active['end_utc'])
        self.assertEqual(active['project_id'], pid)
        self.call(f"/api/entries/{started['id']}", 'PUT', {'description': 'Study maths'})
        self.call('/api/timer/stop', 'POST', {})
        _, state = self.call('/api/state')
        active = next(e for e in state['entries'] if e['id'] == started['id'])
        self.assertEqual(active['description'], 'Study maths')
        self.assertIsNotNone(active['end_utc'])

    def test_manual_entry_edit_delete_and_validation(self):
        bad, _ = self.call('/api/entries', 'POST', {'description': 'Bad', 'start': '2026-10-27T12:00:00Z', 'end': '2026-10-27T11:00:00Z'})
        self.assertEqual(bad, 400)
        _, created = self.call('/api/entries', 'POST', {'description': 'Physics', 'start': '2026-10-27T12:00:00+01:00', 'end': '2026-10-27T13:00:00+01:00'})
        self.call(f"/api/entries/{created['id']}", 'PUT', {'description': 'Physics revision'})
        _, state = self.call('/api/state')
        self.assertEqual(next(e for e in state['entries'] if e['id'] == created['id'])['description'], 'Physics revision')
        self.call(f"/api/entries/{created['id']}", 'DELETE', {})
        _, state = self.call('/api/state')
        self.assertFalse(any(e['id'] == created['id'] for e in state['entries']))

    def test_cross_origin_write_blocked(self):
        status, _ = self.call('/api/projects', 'POST', {'name': 'Should not exist'}, origin='https://evil.example')
        self.assertEqual(status, 403)


if __name__ == '__main__':
    unittest.main()
