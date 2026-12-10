# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `50b6b13` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,795 | 0.8800× | 0.89× | ✅ |
| echo-1k | 16,961 | 18,757 | 0.9042× | 0.91× | ✅ |
| json | 22,144 | 23,633 | 0.9370× | 0.95× | ✅ |
| service-health | 16,502 | 18,355 | 0.8991× | 0.91× | ✅ |
| websocket | 7,001 | 8,509 | 0.8228× | 0.82× | ✅ |
| timer | 205,890 | 327,759 | 0.6282× | 0.63× | ✅ |
| app | 130,134 | 141,509 | 0.9196× | 0.92× | ✅ |
| http2 | 19,999 | 21,355 | 0.9365× | 0.92× | ✅ |
| table | 222,452 | 247,216 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,931 | 33,517 | 0.9825× | 0.98× | ✅ |
| mysql | 50,717 | 52,295 | 0.9698× | 0.97× | ✅ |
| http-client | 35,510 | 37,709 | 0.9417× | 0.93× | ✅ |
| gzip | 194,717 | 197,661 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,134 | 181,777 | 0.9910× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,948 | 0.9713× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,726 | 8,137 | 0.9495× | 0.95× | ✅ |
| connect | 18,576 | 20,528 | 0.9049× | 0.89× | ✅ |
| https | 106,751 | 109,319 | 0.9765× | 0.98× | ✅ |
| wss | 102,117 | 105,221 | 0.9705× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,901 | 17,786 | 0.8940× | 0.89× | ✅ |
| http2-concurrent | 359,882 | 419,456 | 0.8580× | 0.85× | ✅ |
| websocket-64k | 84,927 | 159,951 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,337 | 0.6540× | 0.65× | ✅ |
| upload | 417,445 | 1,260,596 | 0.3311× | 0.34× | ✅ |
| static | 33,309 | 64,829 | 0.5138× | 0.52× | ✅ |
| client | 18,912 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,112 | 21,785 | 0.9232× | 0.93× | ✅ |
| pgsql | 23,182 | 25,408 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,246 | 87,817 | 0.9593× | 0.96× | ✅ |
| dns | 231,227 | 234,247 | 0.9871× | 0.99× | ✅ |
| file | 104,174 | 134,337 | 0.7755× | 0.79× | ✅ |

Geometric mean 0.8369×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
