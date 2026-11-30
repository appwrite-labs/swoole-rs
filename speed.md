# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `341aeae` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,719 | 15,210 | 0.9019× | 0.91× | ✅ |
| echo-1k | 16,758 | 18,165 | 0.9225× | 0.92× | ✅ |
| json | 22,050 | 23,173 | 0.9515× | 0.95× | ✅ |
| service-health | 16,305 | 17,786 | 0.9167× | 0.92× | ✅ |
| websocket | 6,736 | 8,189 | 0.8226× | 0.81× | ✅ |
| timer | 201,963 | 314,041 | 0.6431× | 0.65× | ✅ |
| app | 127,517 | 135,965 | 0.9379× | 0.93× | ✅ |
| http2 | 19,167 | 20,503 | 0.9349× | 0.92× | ✅ |
| table | 194,790 | 201,885 | 0.9649× | 0.96× | ✅ |
| channel | 137,019 | 154,690 | 0.8858× | 0.88× | ✅ |
| task | 32,072 | 33,270 | 0.9640× | 0.96× | ✅ |
| mysql | 50,293 | 51,088 | 0.9844× | 0.97× | ✅ |
| http-client | 33,653 | 35,793 | 0.9402× | 0.93× | ✅ |
| gzip | 194,290 | 197,095 | 0.9858× | 0.99× | ✅ |
| websocket-deflate | 180,025 | 181,565 | 0.9915× | 0.99× | ✅ |
| tcp-length | 4,662 | 4,763 | 0.9788× | 0.96× | ✅ |
| tcp-eof | 5,067 | 10,231 | 0.4952× | 0.5× | ✅ |
| udp | 7,616 | 7,987 | 0.9536× | 0.95× | ✅ |
| connect | 17,494 | 18,734 | 0.9338× | 0.93× | ✅ |
| https | 106,284 | 108,809 | 0.9768× | 0.98× | ✅ |
| wss | 101,572 | 104,798 | 0.9692× | 0.97× | ✅ |
| atomic | 50,423 | 51,285 | 0.9832× | 0.97× | ✅ |
| process-mode | 15,403 | 17,021 | 0.9049× | 0.89× | ✅ |
| http2-concurrent | 366,974 | 409,088 | 0.8971× | 0.89× | ✅ |
| websocket-64k | 90,036 | 159,684 | 0.5638× | 0.57× | ✅ |
| websocket-fragmented | 11,963 | 16,364 | 0.7310× | 0.72× | ✅ |
| upload | 418,906 | 1,322,429 | 0.3168× | 0.32× | ✅ |
| static | 25,445 | 41,092 | 0.6192× | 0.62× | ✅ |
| client | 18,599 | 19,730 | 0.9427× | 0.93× | ✅ |
| socket | 19,835 | 21,035 | 0.9430× | 0.93× | ✅ |
| pgsql | 22,890 | 24,662 | 0.9282× | 0.92× | ✅ |
| sqlite | 23,478 | 25,268 | 0.9291× | 0.93× | ✅ |
| curl | 86,069 | 90,422 | 0.9519× | 0.95× | ✅ |
| dns | 230,182 | 232,433 | 0.9903× | 0.99× | ✅ |
| file | 108,735 | 131,065 | 0.8296× | 0.83× | ✅ |

Geometric mean 0.8539×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
