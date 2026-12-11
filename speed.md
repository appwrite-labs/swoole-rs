# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `2426c2d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,905 | 15,796 | 0.8803× | 0.89× | ✅ |
| echo-1k | 16,961 | 18,757 | 0.9042× | 0.91× | ✅ |
| json | 22,144 | 23,633 | 0.9370× | 0.95× | ✅ |
| service-health | 16,502 | 18,355 | 0.8991× | 0.91× | ✅ |
| websocket | 7,001 | 8,498 | 0.8239× | 0.82× | ✅ |
| timer | 205,941 | 327,542 | 0.6287× | 0.63× | ✅ |
| app | 130,105 | 141,471 | 0.9197× | 0.92× | ✅ |
| http2 | 20,000 | 21,354 | 0.9366× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,524 | 0.9822× | 0.98× | ✅ |
| mysql | 50,716 | 52,296 | 0.9698× | 0.97× | ✅ |
| http-client | 35,541 | 37,703 | 0.9426× | 0.93× | ✅ |
| gzip | 194,721 | 197,665 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,134 | 181,777 | 0.9910× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,397 | 0.4971× | 0.5× | ✅ |
| udp | 7,734 | 8,137 | 0.9505× | 0.95× | ✅ |
| connect | 18,604 | 20,589 | 0.9036× | 0.89× | ✅ |
| https | 106,756 | 109,362 | 0.9762× | 0.98× | ✅ |
| wss | 102,117 | 105,229 | 0.9704× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,900 | 17,842 | 0.8911× | 0.89× | ✅ |
| http2-concurrent | 359,742 | 422,113 | 0.8522× | 0.85× | ✅ |
| websocket-64k | 84,928 | 160,004 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,408 | 0.6513× | 0.65× | ✅ |
| upload | 417,441 | 1,260,672 | 0.3311× | 0.34× | ✅ |
| static | 33,272 | 64,778 | 0.5136× | 0.52× | ✅ |
| client | 18,913 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,113 | 21,774 | 0.9237× | 0.93× | ✅ |
| pgsql | 23,182 | 25,410 | 0.9123× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,298 | 87,965 | 0.9583× | 0.96× | ✅ |
| dns | 231,298 | 234,534 | 0.9862× | 0.99× | ✅ |
| file | 104,088 | 134,173 | 0.7758× | 0.79× | ✅ |

Geometric mean 0.8365×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
