# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `e385a00` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,952 | 15,747 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,050 | 18,697 | 0.9119× | 0.91× | ✅ |
| json | 22,218 | 23,609 | 0.9410× | 0.95× | ✅ |
| service-health | 16,584 | 18,369 | 0.9028× | 0.91× | ✅ |
| websocket | 7,036 | 8,485 | 0.8292× | 0.82× | ✅ |
| timer | 204,042 | 274,554 | 0.7432× | 0.75185× | ✅ |
| app | 130,098 | 139,545 | 0.9323× | 0.92× | ✅ |
| http2 | 19,307 | 21,459 | 0.8997× | 0.9× | ✅ |
| table | 221,694 | 245,934 | 0.9014× | 0.91× | ✅ |
| channel | 93,053 | 101,713 | 0.9149× | 0.9× | ✅ |
| task | 32,986 | 33,350 | 0.9891× | 0.98× | ✅ |
| mysql | 50,798 | 51,617 | 0.9841× | 0.97× | ✅ |
| http-client | 34,673 | 37,452 | 0.9258× | 0.93× | ✅ |
| gzip | 194,704 | 197,583 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,840 | 4,967 | 0.9746× | 0.96× | ✅ |
| tcp-eof | 5,208 | 10,409 | 0.5004× | 0.5× | ✅ |
| udp | 7,733 | 8,163 | 0.9474× | 0.95× | ✅ |
| connect | 18,616 | 20,399 | 0.9126× | 0.89714× | ✅ |
| https | 106,806 | 109,072 | 0.9792× | 0.98× | ✅ |
| wss | 102,150 | 105,059 | 0.9723× | 0.97× | ✅ |
| atomic | 51,087 | 51,698 | 0.9882× | 0.98× | ✅ |
| process-mode | 16,003 | 16,801 | 0.9525× | 0.94295× | ✅ |
| http2-concurrent | 363,638 | 426,767 | 0.8521× | 0.85× | ✅ |
| websocket-64k | 84,982 | 159,955 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,078 | 16,765 | 0.6608× | 0.67× | ✅ |
| upload | 417,464 | 1,260,396 | 0.3312× | 0.34× | ✅ |
| static | 33,478 | 64,622 | 0.5181× | 0.52× | ✅ |
| client | 18,997 | 20,190 | 0.9409× | 0.93× | ✅ |
| socket | 20,202 | 21,493 | 0.9399× | 0.93× | ✅ |
| pgsql | 23,337 | 26,652 | 0.8756× | 0.88× | ✅ |
| sqlite | 23,772 | 25,853 | 0.9195× | 0.92× | ✅ |
| curl | 84,106 | 87,795 | 0.9580× | 0.96× | ✅ |
| dns | 231,548 | 233,624 | 0.9911× | 0.99× | ✅ |
| file | 103,842 | 129,526 | 0.8017× | 0.79× | ✅ |

Geometric mean 0.8446×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
