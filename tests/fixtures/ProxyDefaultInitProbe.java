import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Proxy;

public final class ProxyDefaultInitProbe {
    private static String initialized = "";

    private static String mark(String name) {
        initialized += name;
        return name;
    }

    public interface Ancestor {
        String MARK = mark("A");

        default int value() {
            return 1;
        }
    }

    public interface Inherited extends Ancestor {
        String MARK = mark("I");
    }

    public interface Overridden extends Ancestor {
        String MARK = mark("O");

        @Override default int value() {
            return 2;
        }
    }

    public static final class Argument {
        static final String MARK = mark("P");
    }

    public interface AbstractParameter {
        void consume(Argument value);
    }

    public static void main(String[] args) {
        ClassLoader loader = ProxyDefaultInitProbe.class.getClassLoader();
        Class<?>[] types = {Inherited.class, Overridden.class};
        Class<?> type = Proxy.getProxyClass(loader, types);
        System.out.println("class " + initialized);
        InvocationHandler handler = (proxy, method, values) -> 3;
        Object first = Proxy.newProxyInstance(loader, types, handler);
        System.out.println("instance " + initialized + ":" + (first.getClass() == type));
        Object second = Proxy.newProxyInstance(loader, types, handler);
        System.out.println("second " + initialized + ":" + (second.getClass() == type));
        Proxy.newProxyInstance(loader, new Class<?>[] {AbstractParameter.class}, handler);
        System.out.println("parameter " + initialized);
    }
}
