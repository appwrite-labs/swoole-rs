# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `3bcaf9d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,745 | 0.8829× | 0.89× | ✅ |
| echo-1k | 16,961 | 18,706 | 0.9067× | 0.91× | ✅ |
| json | 22,144 | 23,582 | 0.9390× | 0.95× | ✅ |
| service-health | 16,502 | 18,355 | 0.8991× | 0.91× | ✅ |
| websocket | 7,001 | 8,478 | 0.8258× | 0.82× | ✅ |
| timer | 205,937 | 327,443 | 0.6289× | 0.63× | ✅ |
| app | 130,106 | 141,523 | 0.9193× | 0.92× | ✅ |
| http2 | 19,994 | 21,350 | 0.9365× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,932 | 33,520 | 0.9825× | 0.98× | ✅ |
| mysql | 50,717 | 52,280 | 0.9701× | 0.97× | ✅ |
| http-client | 35,548 | 37,706 | 0.9427× | 0.93× | ✅ |
| gzip | 194,717 | 197,665 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,134 | 181,777 | 0.9910× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,397 | 0.4971× | 0.5× | ✅ |
| udp | 7,734 | 8,137 | 0.9504× | 0.95× | ✅ |
| connect | 18,604 | 20,593 | 0.9034× | 0.89× | ✅ |
| https | 106,750 | 109,370 | 0.9760× | 0.98× | ✅ |
| wss | 102,117 | 105,243 | 0.9703× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,900 | 17,838 | 0.8913× | 0.89× | ✅ |
| http2-concurrent | 359,824 | 422,108 | 0.8524× | 0.85× | ✅ |
| websocket-64k | 84,936 | 159,999 | 0.5309× | 0.54× | ✅ |
| websocket-fragmented | 11,336 | 17,412 | 0.6511× | 0.65× | ✅ |
| upload | 417,435 | 1,260,675 | 0.3311× | 0.34× | ✅ |
| static | 33,261 | 64,767 | 0.5135× | 0.52× | ✅ |
| client | 18,913 | 20,472 | 0.9239× | 0.93× | ✅ |
| socket | 20,113 | 21,778 | 0.9235× | 0.93× | ✅ |
| pgsql | 23,183 | 25,410 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,744 | 25,901 | 0.9167× | 0.92× | ✅ |
| curl | 84,253 | 88,054 | 0.9568× | 0.96× | ✅ |
| dns | 231,621 | 234,901 | 0.9860× | 0.99× | ✅ |
| file | 104,088 | 134,169 | 0.7758× | 0.79× | ✅ |

Geometric mean 0.8368×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
