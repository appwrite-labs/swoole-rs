# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `3bcaf9d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,900 | 15,796 | 0.8800× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,754 | 0.9046× | 0.91× | ✅ |
| json | 22,149 | 23,630 | 0.9373× | 0.95× | ✅ |
| service-health | 16,504 | 18,355 | 0.8992× | 0.91× | ✅ |
| websocket | 7,005 | 8,494 | 0.8247× | 0.82× | ✅ |
| timer | 205,924 | 327,985 | 0.6278× | 0.63× | ✅ |
| app | 130,106 | 141,498 | 0.9195× | 0.92× | ✅ |
| http2 | 19,992 | 21,354 | 0.9362× | 0.92× | ✅ |
| table | 222,452 | 247,216 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,618 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,518 | 0.9824× | 0.98× | ✅ |
| mysql | 50,715 | 52,293 | 0.9698× | 0.97× | ✅ |
| http-client | 35,541 | 37,707 | 0.9426× | 0.93× | ✅ |
| gzip | 194,704 | 197,661 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,134 | 181,777 | 0.9910× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,397 | 0.4971× | 0.5× | ✅ |
| udp | 7,734 | 8,137 | 0.9506× | 0.95× | ✅ |
| connect | 18,604 | 20,593 | 0.9034× | 0.89× | ✅ |
| https | 106,746 | 109,367 | 0.9760× | 0.98× | ✅ |
| wss | 102,117 | 105,233 | 0.9704× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,904 | 17,835 | 0.8917× | 0.89× | ✅ |
| http2-concurrent | 359,649 | 422,102 | 0.8520× | 0.85× | ✅ |
| websocket-64k | 84,932 | 159,999 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,336 | 17,411 | 0.6511× | 0.65× | ✅ |
| upload | 417,446 | 1,260,675 | 0.3311× | 0.34× | ✅ |
| static | 33,261 | 64,767 | 0.5135× | 0.52× | ✅ |
| client | 18,908 | 20,468 | 0.9238× | 0.93× | ✅ |
| socket | 20,112 | 21,774 | 0.9237× | 0.93× | ✅ |
| pgsql | 23,182 | 25,409 | 0.9123× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,313 | 87,753 | 0.9608× | 0.96× | ✅ |
| dns | 230,773 | 234,619 | 0.9836× | 0.99× | ✅ |
| file | 104,078 | 134,258 | 0.7752× | 0.79× | ✅ |

Geometric mean 0.8365×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
