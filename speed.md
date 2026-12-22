# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `6fdc021` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,952 | 15,751 | 0.8858× | 0.89× | ✅ |
| echo-1k | 17,045 | 18,701 | 0.9115× | 0.91× | ✅ |
| json | 22,204 | 23,618 | 0.9401× | 0.95× | ✅ |
| service-health | 16,572 | 18,372 | 0.9020× | 0.91× | ✅ |
| websocket | 7,031 | 8,485 | 0.8287× | 0.82× | ✅ |
| timer | 204,054 | 274,526 | 0.7433× | 0.75× | ✅ |
| app | 130,074 | 139,535 | 0.9322× | 0.92× | ✅ |
| http2 | 19,317 | 21,464 | 0.9000× | 0.9× | ✅ |
| table | 222,192 | 245,931 | 0.9035× | 0.91× | ✅ |
| channel | 93,044 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,990 | 33,347 | 0.9893× | 0.98× | ✅ |
| mysql | 50,800 | 51,613 | 0.9843× | 0.97× | ✅ |
| http-client | 34,679 | 37,456 | 0.9259× | 0.93× | ✅ |
| gzip | 194,708 | 197,583 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,840 | 4,967 | 0.9746× | 0.96× | ✅ |
| tcp-eof | 5,208 | 10,410 | 0.5003× | 0.5× | ✅ |
| udp | 7,731 | 8,163 | 0.9471× | 0.95× | ✅ |
| connect | 18,616 | 20,399 | 0.9126× | 0.89714× | ✅ |
| https | 106,816 | 109,080 | 0.9792× | 0.98× | ✅ |
| wss | 102,150 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,095 | 51,698 | 0.9883× | 0.98× | ✅ |
| process-mode | 16,003 | 16,801 | 0.9525× | 0.94295× | ✅ |
| http2-concurrent | 363,575 | 426,768 | 0.8519× | 0.85× | ✅ |
| websocket-64k | 84,985 | 159,955 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,073 | 16,768 | 0.6604× | 0.67× | ✅ |
| upload | 417,453 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,507 | 64,651 | 0.5183× | 0.52× | ✅ |
| client | 19,000 | 20,189 | 0.9411× | 0.93× | ✅ |
| socket | 20,210 | 21,497 | 0.9401× | 0.93× | ✅ |
| pgsql | 23,343 | 26,651 | 0.8759× | 0.88× | ✅ |
| sqlite | 23,779 | 25,857 | 0.9196× | 0.92× | ✅ |
| curl | 84,263 | 87,799 | 0.9597× | 0.96× | ✅ |
| dns | 231,189 | 233,911 | 0.9884× | 0.99× | ✅ |
| file | 103,845 | 129,528 | 0.8017× | 0.79× | ✅ |

Geometric mean 0.8446×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
