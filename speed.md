# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `47d4c3e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,037 | 15,796 | 0.8887× | 0.89× | ✅ |
| echo-1k | 17,082 | 18,758 | 0.9107× | 0.91× | ✅ |
| json | 22,275 | 23,633 | 0.9425× | 0.95× | ✅ |
| service-health | 16,632 | 18,355 | 0.9061× | 0.91× | ✅ |
| websocket | 7,017 | 8,509 | 0.8246× | 0.82× | ✅ |
| timer | 206,065 | 328,175 | 0.6279× | 0.63× | ✅ |
| app | 130,437 | 141,176 | 0.9239× | 0.92× | ✅ |
| http2 | 19,941 | 21,350 | 0.9340× | 0.92× | ✅ |
| table | 222,580 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,221 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,087 | 33,519 | 0.9871× | 0.98× | ✅ |
| mysql | 50,842 | 52,291 | 0.9723× | 0.97× | ✅ |
| http-client | 35,594 | 37,712 | 0.9438× | 0.93× | ✅ |
| gzip | 194,601 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,174 | 181,777 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,745 | 8,137 | 0.9518× | 0.95× | ✅ |
| connect | 18,593 | 20,589 | 0.9031× | 0.89× | ✅ |
| https | 106,892 | 109,373 | 0.9773× | 0.98× | ✅ |
| wss | 102,128 | 105,250 | 0.9703× | 0.97× | ✅ |
| atomic | 51,138 | 51,703 | 0.9891× | 0.98× | ✅ |
| process-mode | 16,050 | 17,838 | 0.8998× | 0.89× | ✅ |
| http2-concurrent | 360,644 | 422,099 | 0.8544× | 0.85× | ✅ |
| websocket-64k | 84,957 | 160,011 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,419 | 0.6550× | 0.65× | ✅ |
| upload | 417,578 | 1,260,675 | 0.3312× | 0.34× | ✅ |
| static | 33,305 | 64,825 | 0.5138× | 0.52× | ✅ |
| client | 19,035 | 20,469 | 0.9300× | 0.93× | ✅ |
| socket | 20,250 | 21,781 | 0.9297× | 0.93× | ✅ |
| pgsql | 23,283 | 25,381 | 0.9174× | 0.92× | ✅ |
| sqlite | 23,882 | 25,887 | 0.9225× | 0.92× | ✅ |
| curl | 84,406 | 88,018 | 0.9590× | 0.96× | ✅ |
| dns | 230,951 | 234,551 | 0.9847× | 0.99× | ✅ |
| file | 110,143 | 140,042 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8397×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
