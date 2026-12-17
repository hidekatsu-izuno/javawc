import java.lang.StackWalker.Option;
import java.lang.StackWalker.StackFrame;
import java.util.Set;
import java.util.stream.Stream;

public class StackWalkerProbe {
    static class Inner {
        static void inspect(StackWalker walker, int value) {
            System.out.println(walker.getCallerClass() == StackWalkerProbe.class);
            StackFrame frame = walker.walk(s -> s.findFirst().get());
            System.out.println(frame.getClassName());
            System.out.println(frame.getDeclaringClass() == Inner.class);
            System.out.println(frame.getMethodName());
            System.out.println(frame.getDescriptor());
            System.out.println(frame.getMethodType().toMethodDescriptorString());
            System.out.println(frame.getByteCodeIndex());
            System.out.println(frame.getFileName());
            System.out.println(frame.getLineNumber());
            System.out.println(frame.isNativeMethod());
            System.out.println(frame.toStackTraceElement().toString());
            walker.forEach(f -> System.out.println(f.getMethodName() + "/" + f.getByteCodeIndex()));
            for (StackTraceElement e : new Exception().getStackTrace()) System.out.println(e);
        }
    }
    public static void main(String[] args) {
        StackWalker walker = StackWalker.getInstance(Set.of(Option.RETAIN_CLASS_REFERENCE), 1);
        Inner.inspect(walker, 42);
        StackWalker basic = StackWalker.getInstance();
        StackFrame frame = basic.walk(s -> s.findFirst().get());
        try { frame.getDeclaringClass(); } catch (UnsupportedOperationException e) { System.out.println("no class"); }
        try { frame.getMethodType(); } catch (UnsupportedOperationException e) { System.out.println("no type"); }
        try { basic.getCallerClass(); } catch (UnsupportedOperationException e) { System.out.println("no caller"); }
        try { walker.getCallerClass(); } catch (IllegalCallerException e) { System.out.println("bottom"); }
        try { StackWalker.getInstance(Set.of(), 0); } catch (IllegalArgumentException e) { System.out.println("depth"); }
        try { StackWalker.getInstance((Option)null); } catch (NullPointerException e) { System.out.println("null"); }
        try { walker.walk(s -> { throw new IllegalStateException(); }); } catch (IllegalStateException e) { System.out.println("callback"); }
        Stream<StackFrame> escaped = basic.walk(s -> s);
        try { escaped.count(); } catch (IllegalStateException e) { System.out.println("closed"); }
        StackWalker single = StackWalker.getInstance(Option.RETAIN_CLASS_REFERENCE);
        System.out.println(single.walk(s -> s.findFirst().get()).getDeclaringClass() == StackWalkerProbe.class);
        if (args.length > 0) {
            try { frame.getDescriptor(); } catch (UnsupportedOperationException e) { System.out.println("no descriptor"); }
            StackWalker drop = StackWalker.getInstance(Set.of(Option.valueOf("DROP_METHOD_INFO")));
            StackFrame f = drop.walk(s -> s.findFirst().get());
            System.out.println(f.getClassName());
            try { f.getMethodName(); } catch (UnsupportedOperationException e) { System.out.println("dropped"); }
        }
    }
}
