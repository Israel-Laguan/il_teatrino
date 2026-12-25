"""A small client for `jd mcp`, which talks to the running editor of a project."""
import json
import subprocess


class Client:
    def __init__(self, project):
        self.proc = subprocess.Popen(['jd', 'mcp', '--project', str(project)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.last = 0
        self.request('initialize', protocolVersion='2024-11-05', capabilities={}, clientInfo=dict(name='il-teatrino-checks', version='1'))
        self.send(dict(method='notifications/initialized'))

    def send(self, message):
        self.proc.stdin.write(json.dumps(dict(jsonrpc='2.0', **message))+'\n')
        self.proc.stdin.flush()

    def request(self, method, **params):
        self.last += 1
        self.send(dict(id=self.last, method=method, params=params))
        while line := self.proc.stdout.readline():
            answer = json.loads(line)
            if answer.get('id') == self.last:
                if 'error' in answer:
                    raise RuntimeError(f'{method}: {answer["error"]}')
                return answer['result']
        raise RuntimeError('jd mcp has stopped')

    def call(self, tool, /, **arguments):
        """Call one of Jackdaw's MCP tools and return its text."""
        result = self.request('tools/call', name=tool, arguments=arguments)
        text = '\n'.join(c['text'] for c in result.get('content', []) if c.get('type') == 'text')
        if result.get('isError'):
            raise RuntimeError(f'{tool}: {text}')
        return text

    def op(self, name, /, *, history=False, **params):
        """Call an Il Teatrino operator. A refusal raises with the reason that the editor gives."""
        text = self.call('call_operator', id=f'il_teatrino.{name}', params=params, history=history)
        # Loading a model runs on over the next frames.
        if 'finished' not in text.lower() and '"running"' not in text:
            raise RuntimeError(f'{name}: {text}')
        return text

    def close(self):
        self.proc.stdin.close()
        try:
            self.proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait()
