# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `dce1564` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,905 | 15,792 | 0.8805× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,754 | 0.9046× | 0.91× | ✅ |
| json | 22,149 | 23,630 | 0.9373× | 0.95× | ✅ |
| service-health | 16,504 | 18,351 | 0.8994× | 0.91× | ✅ |
| websocket | 7,006 | 8,509 | 0.8233× | 0.82× | ✅ |
| timer | 205,939 | 327,493 | 0.6288× | 0.63× | ✅ |
| app | 130,063 | 141,457 | 0.9195× | 0.92× | ✅ |
| http2 | 20,000 | 21,354 | 0.9366× | 0.92× | ✅ |
| table | 222,452 | 247,212 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,520 | 0.9823× | 0.98× | ✅ |
| mysql | 50,720 | 52,291 | 0.9700× | 0.97× | ✅ |
| http-client | 35,507 | 37,711 | 0.9415× | 0.93× | ✅ |
| gzip | 194,735 | 197,665 | 0.9852× | 0.99× | ✅ |
| websocket-deflate | 180,134 | 181,777 | 0.9910× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,945 | 0.9720× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,385 | 0.4977× | 0.5× | ✅ |
| udp | 7,725 | 8,136 | 0.9496× | 0.95× | ✅ |
| connect | 18,600 | 20,593 | 0.9032× | 0.89× | ✅ |
| https | 106,751 | 109,370 | 0.9761× | 0.98× | ✅ |
| wss | 102,117 | 105,243 | 0.9703× | 0.97× | ✅ |
| atomic | 51,017 | 51,703 | 0.9867× | 0.98× | ✅ |
| process-mode | 15,899 | 17,835 | 0.8915× | 0.89× | ✅ |
| http2-concurrent | 359,646 | 422,097 | 0.8520× | 0.85× | ✅ |
| websocket-64k | 84,928 | 160,011 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,419 | 0.6509× | 0.65× | ✅ |
| upload | 417,441 | 1,260,679 | 0.3311× | 0.34× | ✅ |
| static | 33,290 | 64,772 | 0.5140× | 0.52× | ✅ |
| client | 18,912 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,118 | 21,785 | 0.9235× | 0.93× | ✅ |
| pgsql | 23,183 | 25,409 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,746 | 25,901 | 0.9168× | 0.92× | ✅ |
| curl | 84,248 | 87,879 | 0.9587× | 0.96× | ✅ |
| dns | 231,621 | 235,004 | 0.9856× | 0.99× | ✅ |
| file | 104,160 | 134,337 | 0.7754× | 0.79× | ✅ |

Geometric mean 0.8365×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
