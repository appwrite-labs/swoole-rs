# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `84dabc3` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,905 | 15,792 | 0.8805× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,757 | 0.9045× | 0.91× | ✅ |
| json | 22,148 | 23,633 | 0.9372× | 0.95× | ✅ |
| service-health | 16,504 | 18,351 | 0.8994× | 0.91× | ✅ |
| websocket | 7,006 | 8,509 | 0.8233× | 0.82× | ✅ |
| timer | 205,902 | 327,648 | 0.6284× | 0.63× | ✅ |
| app | 130,087 | 141,523 | 0.9192× | 0.92× | ✅ |
| http2 | 19,990 | 21,355 | 0.9361× | 0.92× | ✅ |
| table | 222,452 | 247,216 | 0.8998× | 0.91× | ✅ |
| channel | 92,061 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,932 | 33,520 | 0.9824× | 0.98× | ✅ |
| mysql | 50,716 | 52,295 | 0.9698× | 0.97× | ✅ |
| http-client | 35,504 | 37,709 | 0.9415× | 0.93× | ✅ |
| gzip | 194,714 | 197,661 | 0.9851× | 0.99× | ✅ |
| websocket-deflate | 180,134 | 181,777 | 0.9910× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,388 | 0.4975× | 0.5× | ✅ |
| udp | 7,725 | 8,137 | 0.9494× | 0.95× | ✅ |
| connect | 18,576 | 20,528 | 0.9049× | 0.89× | ✅ |
| https | 106,746 | 109,322 | 0.9764× | 0.98× | ✅ |
| wss | 102,113 | 105,230 | 0.9704× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,906 | 17,793 | 0.8940× | 0.89× | ✅ |
| http2-concurrent | 359,904 | 419,455 | 0.8580× | 0.85× | ✅ |
| websocket-64k | 84,930 | 159,951 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,337 | 0.6540× | 0.65× | ✅ |
| upload | 417,427 | 1,260,596 | 0.3311× | 0.34× | ✅ |
| static | 33,233 | 64,753 | 0.5132× | 0.52× | ✅ |
| client | 18,913 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,112 | 21,785 | 0.9232× | 0.93× | ✅ |
| pgsql | 23,184 | 25,410 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,309 | 87,879 | 0.9594× | 0.96× | ✅ |
| dns | 231,655 | 234,819 | 0.9865× | 0.99× | ✅ |
| file | 104,161 | 134,341 | 0.7753× | 0.79× | ✅ |

Geometric mean 0.8369×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
