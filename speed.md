# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `3bcaf9d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,796 | 0.8800× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,754 | 0.9046× | 0.91× | ✅ |
| json | 22,149 | 23,630 | 0.9373× | 0.95× | ✅ |
| service-health | 16,504 | 18,355 | 0.8992× | 0.91× | ✅ |
| websocket | 7,006 | 8,497 | 0.8245× | 0.82× | ✅ |
| timer | 205,930 | 327,532 | 0.6287× | 0.63× | ✅ |
| app | 130,053 | 141,209 | 0.9210× | 0.92× | ✅ |
| http2 | 19,994 | 21,350 | 0.9365× | 0.92× | ✅ |
| table | 222,452 | 247,216 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,932 | 33,517 | 0.9826× | 0.98× | ✅ |
| mysql | 50,717 | 52,293 | 0.9699× | 0.97× | ✅ |
| http-client | 35,548 | 37,704 | 0.9428× | 0.93× | ✅ |
| gzip | 194,671 | 197,661 | 0.9849× | 0.99× | ✅ |
| websocket-deflate | 180,159 | 181,777 | 0.9911× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,397 | 0.4971× | 0.5× | ✅ |
| udp | 7,734 | 8,137 | 0.9506× | 0.95× | ✅ |
| connect | 18,604 | 20,528 | 0.9063× | 0.89× | ✅ |
| https | 106,746 | 109,320 | 0.9765× | 0.98× | ✅ |
| wss | 102,113 | 105,216 | 0.9705× | 0.97× | ✅ |
| atomic | 51,012 | 51,703 | 0.9866× | 0.98× | ✅ |
| process-mode | 15,899 | 17,785 | 0.8940× | 0.89× | ✅ |
| http2-concurrent | 359,913 | 419,456 | 0.8580× | 0.85× | ✅ |
| websocket-64k | 84,927 | 159,950 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,337 | 0.6540× | 0.65× | ✅ |
| upload | 417,436 | 1,260,593 | 0.3311× | 0.34× | ✅ |
| static | 33,254 | 64,746 | 0.5136× | 0.52× | ✅ |
| client | 18,912 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,113 | 21,774 | 0.9237× | 0.93× | ✅ |
| pgsql | 23,183 | 25,411 | 0.9123× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,312 | 87,876 | 0.9594× | 0.96× | ✅ |
| dns | 231,715 | 234,657 | 0.9875× | 0.99× | ✅ |
| file | 104,094 | 134,258 | 0.7753× | 0.79× | ✅ |

Geometric mean 0.8371×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
