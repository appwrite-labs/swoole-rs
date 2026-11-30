<?php
$mode=$argv[1];
function check(bool $ok,string $message):void {if(!$ok)throw new RuntimeException($message);}
final class WitnessState {public static array $events=[];public static array $weak=[];public static ?WeakReference $context=null;public static ?WeakReference $victim=null;public static array $calls=['remove-mid'=>0,'victim'=>0];}
// lookup() keeps a clone of the cluster it is given and pops nodes from that.
final class WitnessCluster extends Swoole\NameResolver\Cluster {
    public function __construct(private string $id,private array $queue,private string $mode) {WitnessState::$weak[]=WeakReference::create($this);}
    public function __clone() {WitnessState::$events[]='clone:'.$this->id;WitnessState::$weak[]=WeakReference::create($this);}
    public function count(): int {WitnessState::$events[]='count:'.$this->id;return count($this->queue);}
    public function pop(): array|false {
        WitnessState::$events[]='pop:'.$this->id;
        if($this->mode==='pop-throw')throw new RuntimeException('pop-stop');
        if($this->mode==='bailout'){echo "native-effect-bailout\n";exit(43);}
        if($this->mode==='mutate-port')WitnessState::$context->get()->__construct(AF_INET,false);
        return array_shift($this->queue)??false;
    }
    public function __destruct(){WitnessState::$events[]='dtor:'.$this->id;}
}
final class WitnessResolver extends Swoole\NameResolver {
    private int $calls=0;
    public function __construct(private string $mode){}
    public function join(string $name,string $ip,int $port,array $options=[]):bool{return true;}
    public function leave(string $name,string $ip,int $port):bool{return true;}
    public function getCluster(string $name):?Swoole\NameResolver\Cluster{return null;}
    public function lookup(string $name) {
        WitnessState::$events[]='lookup:'.bin2hex($name);++$this->calls;
        if($this->mode==='remove-mid'){++WitnessState::$calls['remove-mid'];if($victim=WitnessState::$victim->get())swoole_name_resolver_remove($victim);return false;}
        if($this->mode==='victim'){++WitnessState::$calls['victim'];return '10.0.0.8';}
        if($this->mode==='lookup-throw')throw new RuntimeException('lookup-stop');
        if($this->mode==='string')return '10.0.0.9';
        if($this->mode==='binary-string')return "final\0node";
        if($this->mode==='foreign-cluster')return new ArrayObject();
        $nodes=match($this->mode){
            'cycle'=>[['host'=>'10.0.0.1','port'=>19],['host'=>'::1','port'=>6],['host'=>'10.0.0.2','port'=>42]],
            'binary-host'=>[['host'=>"one\0node",'port'=>19]],
            'negative-port'=>[['host'=>'10.0.0.1','port'=>-19]],
            'string-port'=>[['host'=>'10.0.0.1','port'=>'00042']],
            'missing-port'=>[['host'=>'10.0.0.1']],
            default=>[['host'=>'10.0.0.1','port'=>19],['host'=>'10.0.0.2','port'=>7]],
        };
        return new WitnessCluster((string)$this->calls,$nodes,$this->mode);
    }
}
$warnings=[];set_error_handler(static function(int $severity,string $message)use(&$warnings):bool{$warnings[]=[$severity,$message];return true;});
if($mode==='remove-mid'){
    // An earlier resolver removes a later one mid-lookup: the lookup still asks it, and the
    // context it answered keeps it until the next lookup resets that state.
    $victim=new WitnessResolver('victim');WitnessState::$victim=WeakReference::create($victim);$remover=new WitnessResolver('remove-mid');
    check(swoole_name_resolver_add($remover)&&swoole_name_resolver_add($victim),'register');$victim=null;
    $ctx=new Swoole\NameResolver\Context(AF_INET);$results=[];
    for($i=0;$i<2;++$i)$results[]=[swoole_name_resolver_lookup('127.0.0.1',$ctx),WitnessState::$victim->get()!==null];
    check($results===[['10.0.0.8',true],['127.0.0.1',false]]&&WitnessState::$calls===['remove-mid'=>2,'victim'=>1],'remove-mid:'.json_encode([$results,WitnessState::$calls]));
    check(swoole_name_resolver_remove($remover),'remove');check($warnings===[],'warnings:'.json_encode($warnings));
    echo json_encode(['mode'=>$mode,'results'=>$results,'calls'=>WitnessState::$calls,'events'=>WitnessState::$events],JSON_THROW_ON_ERROR),"\n";exit(0);
}
$resolver=new WitnessResolver($mode);check(swoole_name_resolver_add($resolver),'register');
$ctx=new Swoole\NameResolver\Context(AF_INET,true);$weak=WeakReference::create($ctx);WitnessState::$context=$weak;$results=[];$exception=null;
try {
    $count=match($mode){'cycle'=>4,'string'=>2,default=>1};
    for($i=0;$i<$count;++$i)$results[]=swoole_name_resolver_lookup('127.0.0.1',$ctx);
}catch(Throwable $error){$exception=$error::class.':'.$error->getMessage();$error=null;}
$node='ValueError:NameResolver node must contain a valid IP host and an integer port between 1 and 65535';
$expected=match($mode){
    // An answered or drained lookup ends the context's lookups of that name: the resolver is not asked again.
    'string'=>['10.0.0.9',''],
    'cycle'=>['10.0.0.1:19','10.0.0.2:42','',''],
    // The context is in use for as long as its lookup runs.
    'mutate-port'=>'Error:NameResolver Context is already in use',
    'lookup-throw'=>'RuntimeException:lookup-stop','pop-throw'=>'RuntimeException:pop-stop',
    'binary-string'=>'ValueError:NameResolver::lookup() returned an invalid IP address for the requested family',
    'foreign-cluster'=>'TypeError:NameResolver::lookup() must return a Cluster, node array, IP string, false or null',
    'binary-host','negative-port','string-port','missing-port'=>$node,
};
if(is_string($expected))check($exception===$expected&&$results===[],'exception preserved:'.$exception);
else check($exception===null&&$results===$expected,'exact results:'.$exception.json_encode($results));
$ctx=null;gc_collect_cycles();check($weak->get()===null,'context collected');
// Removing the resolver releases the list's reference, so the last one goes with $resolver.
check(swoole_name_resolver_remove($resolver),'remove');$weakResolver=WeakReference::create($resolver);$resolver=null;check($weakResolver->get()===null,'resolver released');foreach(WitnessState::$weak as $item)check($item->get()===null,'cluster collected');
check($warnings===[],'warnings:'.json_encode($warnings));
if($mode==='cycle')check(WitnessState::$events===['lookup:3132372e302e302e31','clone:1','dtor:1','pop:1','pop:1','pop:1','pop:1','dtor:1'],'exact clone/pop/destructor ordering:'.json_encode(WitnessState::$events));
echo json_encode(['mode'=>$mode,'results'=>$results,'exception'=>$exception,'events'=>WitnessState::$events,'context_and_clusters_collected'=>true,'warnings'=>$warnings],JSON_THROW_ON_ERROR),"\n";
