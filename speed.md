# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b5faa39` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,796 | 0.8800× | 0.89× | ✅ |
| echo-1k | 16,961 | 18,757 | 0.9042× | 0.91× | ✅ |
| json | 22,149 | 23,633 | 0.9372× | 0.95× | ✅ |
| service-health | 16,502 | 18,355 | 0.8991× | 0.91× | ✅ |
| websocket | 7,001 | 8,502 | 0.8235× | 0.82× | ✅ |
| timer | 205,944 | 327,529 | 0.6288× | 0.63× | ✅ |
| app | 130,077 | 141,486 | 0.9194× | 0.92× | ✅ |
| http2 | 19,994 | 21,351 | 0.9365× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,418 | 0.9853× | 0.98× | ✅ |
| mysql | 50,717 | 52,078 | 0.9739× | 0.97× | ✅ |
| http-client | 35,512 | 37,712 | 0.9417× | 0.93× | ✅ |
| gzip | 194,727 | 197,424 | 0.9863× | 0.99× | ✅ |
| websocket-deflate | 180,134 | 181,596 | 0.9919× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,922 | 0.9765× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,362 | 0.4988× | 0.5× | ✅ |
| udp | 7,725 | 8,113 | 0.9522× | 0.95× | ✅ |
| connect | 18,572 | 20,593 | 0.9019× | 0.89× | ✅ |
| https | 106,751 | 109,369 | 0.9761× | 0.98× | ✅ |
| wss | 102,117 | 105,250 | 0.9702× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,906 | 17,838 | 0.8917× | 0.89× | ✅ |
| http2-concurrent | 359,764 | 422,098 | 0.8523× | 0.85× | ✅ |
| websocket-64k | 84,936 | 160,009 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,336 | 17,420 | 0.6508× | 0.65× | ✅ |
| upload | 417,439 | 1,260,676 | 0.3311× | 0.34× | ✅ |
| static | 33,262 | 64,796 | 0.5133× | 0.52× | ✅ |
| client | 18,912 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,117 | 21,786 | 0.9234× | 0.93× | ✅ |
| pgsql | 23,184 | 25,409 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,746 | 25,901 | 0.9168× | 0.92× | ✅ |
| curl | 84,313 | 87,875 | 0.9595× | 0.96× | ✅ |
| dns | 231,475 | 234,665 | 0.9864× | 0.99× | ✅ |
| file | 104,165 | 134,338 | 0.7754× | 0.79× | ✅ |

Geometric mean 0.8369×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
