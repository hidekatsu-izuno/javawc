import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;

public class DirectLookupReferenceProbe {
    static final class Token {
        static { System.out.println("initialized"); }
    }
    private static Token identity(Token x) { return x; }
    private static Token[] vector(Token[] xs, Token x) { xs[0] = x; return xs; }
    private static Token argument() {
        System.out.println("argument");
        return new Token();
    }
    public static void main(String[] args) throws Throwable {
        MethodHandle h = MethodHandles.lookup().findStatic(DirectLookupReferenceProbe.class,
                "identity", MethodType.methodType(Token.class, Token.class));
        System.out.println("resolved");
        Token x = (Token) h.invokeExact(argument());
        System.out.println((Token) h.invokeExact(x) == x);
        Token[] xs = new Token[1];
        Token[] ys = (Token[]) MethodHandles.lookup().findStatic(DirectLookupReferenceProbe.class,
                "vector", MethodType.methodType(Token[].class, Token[].class, Token.class))
                .invokeExact(xs, x);
        System.out.println(xs == ys && ys[0] == x);
    }
}
