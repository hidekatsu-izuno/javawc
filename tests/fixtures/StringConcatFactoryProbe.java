import java.lang.invoke.*;

public class StringConcatFactoryProbe {
    public static void main(String[] args) throws Throwable {
        Exception cause = new Exception();
        System.out.println(new StringConcatException("failure", cause).getCause() == cause);
        System.out.println(new SerializedLambda(StringConcatFactoryProbe.class,
            "java/lang/Runnable", "run", "()V", MethodHandleInfo.REF_invokeStatic,
            "pkg/Owner", "work", "(I)V", "()V", new Object[]{1}));
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodType type = MethodType.methodType(String.class, String.class, int.class, long.class);
        CallSite plain = StringConcatFactory.makeConcat(lookup, "plain", type);
        System.out.println(plain instanceof ConstantCallSite);
        System.out.println(plain.type().equals(type));
        System.out.println((String)plain.getTarget().invokeExact("item", 12, 34L));
        System.out.println(plain.dynamicInvoker().invokeWithArguments(null, -5, 7L));
        Object[] constants = {"東京", 47};
        CallSite rich = StringConcatFactory.makeConcatWithConstants(lookup, "rich", type,
            "\2/\1[\1]/\2=\1!", constants);
        constants[0] = "modified";
        System.out.println(rich.getTarget().invokeWithArguments("a", 7, 8L));
        System.out.println(rich.getTarget().invokeWithArguments("b", 9, 10L));
        CallSite empty = StringConcatFactory.makeConcat(lookup, "empty", MethodType.methodType(String.class));
        System.out.println(((String)empty.getTarget().invokeExact()).isEmpty());
        try {
            StringConcatFactory.makeConcatWithConstants(lookup, "bad", type, "\1");
            throw new AssertionError();
        } catch (StringConcatException expected) {
            System.out.println("mismatch");
        }
        try {
            StringConcatFactory.makeConcat(MethodHandles.publicLookup(), "bad", type);
            throw new AssertionError();
        } catch (StringConcatException expected) {
            System.out.println("lookup");
        }
    }
}
