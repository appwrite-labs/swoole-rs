# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `7c16d27` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,008 | 15,745 | 0.8897× | 0.89× | ✅ |
| echo-1k | 17,060 | 18,706 | 0.9120× | 0.91× | ✅ |
| json | 22,253 | 23,583 | 0.9436× | 0.95× | ✅ |
| service-health | 16,633 | 18,355 | 0.9062× | 0.91× | ✅ |
| websocket | 6,994 | 8,479 | 0.8249× | 0.82× | ✅ |
| timer | 206,087 | 327,426 | 0.6294× | 0.63× | ✅ |
| app | 130,399 | 141,518 | 0.9214× | 0.92× | ✅ |
| http2 | 19,951 | 21,350 | 0.9345× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,085 | 33,517 | 0.9871× | 0.98× | ✅ |
| mysql | 50,852 | 52,291 | 0.9725× | 0.97× | ✅ |
| http-client | 35,593 | 37,712 | 0.9438× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9741× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,385 | 0.5093× | 0.5× | ✅ |
| udp | 7,745 | 8,137 | 0.9519× | 0.95× | ✅ |
| connect | 18,594 | 20,589 | 0.9031× | 0.89× | ✅ |
| https | 106,896 | 109,361 | 0.9775× | 0.98× | ✅ |
| wss | 102,134 | 105,242 | 0.9705× | 0.97× | ✅ |
| atomic | 51,143 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,046 | 17,842 | 0.8993× | 0.89× | ✅ |
| http2-concurrent | 361,029 | 422,098 | 0.8553× | 0.85× | ✅ |
| websocket-64k | 84,963 | 160,011 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,416 | 0.6551× | 0.65× | ✅ |
| upload | 417,577 | 1,260,676 | 0.3312× | 0.34× | ✅ |
| static | 33,317 | 64,836 | 0.5139× | 0.52× | ✅ |
| client | 19,037 | 20,468 | 0.9301× | 0.93× | ✅ |
| socket | 20,251 | 21,781 | 0.9298× | 0.93× | ✅ |
| pgsql | 23,283 | 25,376 | 0.9175× | 0.92× | ✅ |
| sqlite | 23,886 | 25,891 | 0.9226× | 0.92× | ✅ |
| curl | 84,448 | 88,033 | 0.9593× | 0.96× | ✅ |
| dns | 230,892 | 234,594 | 0.9842× | 0.99× | ✅ |
| file | 110,144 | 140,039 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8398×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
