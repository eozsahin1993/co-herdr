#!/usr/bin/env python3
"""A stand-in for Claude's API, for tests/from-nothing.sh: answers every message with one text.

    stand-in-api.py <file for its port> <text>
"""
import http.server
import json
import sys
import time

TEXT = sys.argv[2]


class Answer(http.server.BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'

    def log_message(self, *_):
        pass

    def do_GET(self):
        self.reply(404, 'application/json', b'{}')

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers.get('content-length', 0))) or b'{}')
        if not self.path.startswith('/v1/messages') or 'count_tokens' in self.path:
            return self.reply(200, 'application/json', b'{"input_tokens": 1}')
        message = {'id': 'msg_1', 'type': 'message', 'role': 'assistant', 'model': body.get('model', 'x'), 'content': [],
                   'stop_reason': None, 'stop_sequence': None, 'usage': {'input_tokens': 1, 'output_tokens': 1}}
        if not body.get('stream'):
            message.update(content=[{'type': 'text', 'text': TEXT}], stop_reason='end_turn')
            return self.reply(200, 'application/json', json.dumps(message).encode())
        time.sleep(2)  # herdr has to see it at work
        events = [('message_start', {'message': message}),
                  ('content_block_start', {'index': 0, 'content_block': {'type': 'text', 'text': ''}}),
                  ('content_block_delta', {'index': 0, 'delta': {'type': 'text_delta', 'text': TEXT}}),
                  ('content_block_stop', {'index': 0}),
                  ('message_delta', {'delta': {'stop_reason': 'end_turn', 'stop_sequence': None}, 'usage': {'output_tokens': 9}}),
                  ('message_stop', {})]
        self.reply(200, 'text/event-stream', ''.join(f'event: {name}\ndata: {json.dumps({"type": name, **data})}\n\n' for name, data in events).encode())

    def reply(self, status, kind, data):
        self.send_response(status)
        self.send_header('content-type', kind)
        self.send_header('content-length', str(len(data)))
        self.end_headers()
        self.wfile.write(data)


server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Answer)
server.handle_error = lambda *_: None  # a Claude that ends breaks its connections off
with open(sys.argv[1], 'w') as port:
    port.write(str(server.server_port))
server.serve_forever()
