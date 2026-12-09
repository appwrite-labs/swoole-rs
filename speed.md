# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `840cc4d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,049 | 15,795 | 0.8895× | 0.89× | ✅ |
| echo-1k | 17,094 | 18,757 | 0.9113× | 0.91× | ✅ |
| json | 22,291 | 23,633 | 0.9432× | 0.95× | ✅ |
| service-health | 16,644 | 18,355 | 0.9068× | 0.91× | ✅ |
| websocket | 7,029 | 8,505 | 0.8265× | 0.82× | ✅ |
| timer | 206,122 | 327,782 | 0.6288× | 0.63× | ✅ |
| app | 130,438 | 141,489 | 0.9219× | 0.92× | ✅ |
| http2 | 19,966 | 21,351 | 0.9352× | 0.92× | ✅ |
| table | 222,592 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,233 | 101,618 | 0.9076× | 0.9× | ✅ |
| task | 33,106 | 33,524 | 0.9875× | 0.98× | ✅ |
| mysql | 50,859 | 52,295 | 0.9725× | 0.97× | ✅ |
| http-client | 35,603 | 37,705 | 0.9442× | 0.93× | ✅ |
| gzip | 194,613 | 197,661 | 0.9846× | 0.99× | ✅ |
| websocket-deflate | 180,186 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,829 | 4,945 | 0.9766× | 0.96× | ✅ |
| tcp-eof | 5,196 | 10,388 | 0.5002× | 0.5× | ✅ |
| udp | 7,753 | 8,137 | 0.9528× | 0.95× | ✅ |
| connect | 18,602 | 20,593 | 0.9033× | 0.89× | ✅ |
| https | 106,899 | 109,361 | 0.9775× | 0.98× | ✅ |
| wss | 102,144 | 105,253 | 0.9705× | 0.97× | ✅ |
| atomic | 51,154 | 51,700 | 0.9894× | 0.98× | ✅ |
| process-mode | 16,062 | 17,832 | 0.9007× | 0.89× | ✅ |
| http2-concurrent | 361,135 | 422,100 | 0.8556× | 0.85× | ✅ |
| websocket-64k | 84,973 | 160,011 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,418 | 17,419 | 0.6555× | 0.65× | ✅ |
| upload | 417,583 | 1,260,675 | 0.3312× | 0.34× | ✅ |
| static | 33,305 | 64,825 | 0.5138× | 0.52× | ✅ |
| client | 19,044 | 20,468 | 0.9304× | 0.93× | ✅ |
| socket | 20,262 | 21,786 | 0.9301× | 0.93× | ✅ |
| pgsql | 23,295 | 25,377 | 0.9179× | 0.92× | ✅ |
| sqlite | 23,897 | 25,891 | 0.9230× | 0.92× | ✅ |
| curl | 84,413 | 88,032 | 0.9589× | 0.96× | ✅ |
| dns | 231,352 | 234,490 | 0.9866× | 0.99× | ✅ |
| file | 110,151 | 140,042 | 0.7866× | 0.79× | ✅ |

Geometric mean 0.8397×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
