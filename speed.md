# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `98892a6` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,904 | 15,745 | 0.8831× | 0.89× | ✅ |
| echo-1k | 16,961 | 18,706 | 0.9067× | 0.91× | ✅ |
| json | 22,144 | 23,582 | 0.9390× | 0.95× | ✅ |
| service-health | 16,502 | 18,355 | 0.8991× | 0.91× | ✅ |
| websocket | 7,001 | 8,482 | 0.8253× | 0.82× | ✅ |
| timer | 205,916 | 327,460 | 0.6288× | 0.63× | ✅ |
| app | 130,172 | 141,055 | 0.9228× | 0.92× | ✅ |
| http2 | 19,993 | 21,351 | 0.9364× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,932 | 33,521 | 0.9824× | 0.98× | ✅ |
| mysql | 50,720 | 52,291 | 0.9700× | 0.97× | ✅ |
| http-client | 35,513 | 37,711 | 0.9417× | 0.93× | ✅ |
| gzip | 194,689 | 197,661 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,773 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,385 | 0.4977× | 0.5× | ✅ |
| udp | 7,725 | 8,136 | 0.9495× | 0.95× | ✅ |
| connect | 18,572 | 20,593 | 0.9019× | 0.89× | ✅ |
| https | 106,751 | 109,369 | 0.9761× | 0.98× | ✅ |
| wss | 102,113 | 105,253 | 0.9702× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,905 | 17,834 | 0.8918× | 0.89× | ✅ |
| http2-concurrent | 359,856 | 422,102 | 0.8525× | 0.85× | ✅ |
| websocket-64k | 84,933 | 160,007 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,335 | 17,416 | 0.6509× | 0.65× | ✅ |
| upload | 417,439 | 1,260,676 | 0.3311× | 0.34× | ✅ |
| static | 33,251 | 64,785 | 0.5132× | 0.52× | ✅ |
| client | 18,908 | 20,468 | 0.9238× | 0.93× | ✅ |
| socket | 20,118 | 21,785 | 0.9235× | 0.93× | ✅ |
| pgsql | 23,178 | 25,410 | 0.9122× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,313 | 87,875 | 0.9595× | 0.96× | ✅ |
| dns | 231,171 | 234,619 | 0.9853× | 0.99× | ✅ |
| file | 104,160 | 133,964 | 0.7775× | 0.79× | ✅ |

Geometric mean 0.8368×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
