import java.lang.management.ThreadInfo;
import java.util.Arrays;
import javax.management.openmbean.*;

public class ThreadCompositeProbe {
    static CompositeData data(String name, String[] keys, OpenType<?>[] types, Object[] values, int n)
            throws Exception {
        String[] names = Arrays.copyOf(keys, n);
        CompositeType schema = new CompositeType(name, name, names, names, Arrays.copyOf(types, n));
        return new CompositeDataSupport(schema, names, Arrays.copyOf(values, n));
    }

    static void decode(int n, boolean modules, String name, String state) throws Exception {
        OpenType<?> s = SimpleType.STRING, b = SimpleType.BOOLEAN, i = SimpleType.INTEGER, l = SimpleType.LONG;
        CompositeData frame = data("java.lang.StackTraceElement",
                new String[]{"className","methodName","fileName","lineNumber","nativeMethod",
                        "classLoaderName","moduleName","moduleVersion"},
                new OpenType<?>[]{s,s,s,i,b,s,s,s},
                new Object[]{"App","waitFor","App.java",20,false,"loader","app","1"}, modules ? 8 : 5);
        CompositeData lock = data("lock", new String[]{"className","identityHashCode"},
                new OpenType<?>[]{s,i}, new Object[]{"Guard",42}, 2);
        CompositeData monitor = data("monitor",
                new String[]{"className","identityHashCode","lockedStackDepth","lockedStackFrame"},
                new OpenType<?>[]{s,i,i,frame.getCompositeType()}, new Object[]{"Held",15,0,frame}, 4);
        CompositeData input = data("thread",
                new String[]{"threadId","threadName","threadState","blockedTime","blockedCount",
                        "waitedTime","waitedCount","lockName","lockOwnerId","lockOwnerName","stackTrace",
                        "suspended","inNative","lockInfo","lockedMonitors","lockedSynchronizers","daemon","priority"},
                new OpenType<?>[]{l,s,s,l,l,l,l,s,l,s,new ArrayType<>(1,frame.getCompositeType()),b,b,
                        lock.getCompositeType(),new ArrayType<>(1,monitor.getCompositeType()),
                        new ArrayType<>(1,lock.getCompositeType()),b,i},
                new Object[]{7L,name,state,1L,2L,3L,4L,"Old@ff",5L,"owner",new CompositeData[]{frame},
                        true,true,lock,new CompositeData[]{monitor},new CompositeData[]{lock},true,8}, n);
        try {
            ThreadInfo t = ThreadInfo.from(input);
            System.out.print(t.toString());
            System.out.println(t.getThreadId()+"/"+t.getThreadName()+"/"+t.getThreadState()+"/"+
                    t.getBlockedTime()+"/"+t.getBlockedCount()+"/"+t.getWaitedTime()+"/"+t.getWaitedCount()+"/"+
                    t.isSuspended()+"/"+t.isInNative()+"/"+t.getLockName()+"/"+t.getLockOwnerId()+"/"+
                    t.getLockOwnerName()+"/"+t.getLockInfo()+"/"+Arrays.toString(t.getStackTrace())+"/"+
                    Arrays.toString(t.getLockedMonitors())+"/"+Arrays.toString(t.getLockedSynchronizers()));
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(ThreadInfo.from(null) == null);
        for (int n : new int[]{13,14,16,17,18}) decode(n,false,"worker","BLOCKED");
        decode(18,true,"worker","WAITING");
        decode(13,false,null,"BLOCKED");
        decode(13,false,"worker","UNKNOWN");
    }
}
