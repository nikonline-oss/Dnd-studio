# Fixed source-profile fixtures

Small public-format ZIP artifacts for the `inspect-source` blackbox tests. They are
untrusted input data and are never executed. `source-server` contains a UTF-8 BOM,
CRLF and a loop; `source-client` adds invalid JS with Cyrillic text. The JSON summary
must report the original archive/module hashes and UTF-8 byte lengths without
printing source markers.

| File                      | Bytes | SHA-256                                                            |
| ------------------------- | ----- | ------------------------------------------------------------------ |
| `source-client.dndplugin` | 774   | `444e6a018395baede89a1728041c55c0e8c5a7c28db3ae995f916a39422a93fb` |
| `source-server.dndplugin` | 577   | `5e25b436f5a1b93c1288d22de3c8bac52b19c4bd24ece82fd9112f49bd6c0cca` |

Server bytes:50, SHA-256 `35f63e0f5b53ba23e82f2c7da5d8d548803c815ffe0148114df847c65602e5ee`.
Client bytes:58, SHA-256 `f4b3fef23d212f47d321984ab86b1a50abc04b201819ddb52fd087d97bebec08`.
The recipe below contains every manifest field and the exact source strings; `\ufeff`
and `\r\n` are encoded as BOM/CRLF bytes, not normalized. The manifest has a final newline.

Run from the repository root with Python3 standard library. The test suite reads
these committed artifacts and does not regenerate them or need a ZIP dependency.
STORE compression, entry order, timestamps, version/OS attributes and empty extra/
comment fields are fixed so regeneration is byte-for-byte reproducible.

```python
from pathlib import Path
import hashlib,json,zipfile
out=Path('tools/plugin-tool/tests/fixtures');out.mkdir(exist_ok=True)
server='\ufeff/* SOURCE_SERVER_SENTINEL */\r\nwhile (true) {}\r\n'.encode('utf-8')
client='/* SOURCE_CLIENT_SENTINEL */\r\n{ invalid JS: Пример\r\n'.encode('utf-8')
for with_client in [False,True]:
 suffix='client' if with_client else 'server'
 manifest={'format':3,'id':'cli-source-'+suffix,'name':'Source CLI fixture','version':'1.0.0','kind':'content','authors':['Test fixture'],'license':'MIT','app_compat':'^0.1','dependencies':{},'apiVersion':1,'permissions':{'network':[],'storage':[],'rpc':[]},'entrypoints':{'server':'modules/server.js'}}
 if with_client: manifest['entrypoints']['client']='modules/client.js'
 entries=[('manifest.json',(json.dumps(manifest,ensure_ascii=False,sort_keys=True,separators=(',',':'))+'\n').encode('utf-8')),('modules/server.js',server)]
 if with_client: entries.append(('modules/client.js',client))
 path=out/('source-'+suffix+'.dndplugin')
 with zipfile.ZipFile(path,'w',compression=zipfile.ZIP_STORED) as archive:
  for name,data in entries:
   info=zipfile.ZipInfo(name,date_time=(1980,1,1,0,0,0));info.compress_type=zipfile.ZIP_STORED;info.create_system=3;info.create_version=20;info.extract_version=20;info.external_attr=0o100644<<16;info.internal_attr=0;info.extra=b'';info.comment=b''
   archive.writestr(info,data)
 print(path.name,len(path.read_bytes()),hashlib.sha256(path.read_bytes()).hexdigest())
print('server',len(server),hashlib.sha256(server).hexdigest());print('client',len(client),hashlib.sha256(client).hexdigest())
```

[Public profile contract](../../../../docs/plugin-executable-source.md).
