import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;

public class ProxyMethodCacheProbe {
    public interface Parent {
        String get();
        String other();
    }

    public interface Child extends Parent {}

    public static class Handler implements InvocationHandler {
        Method method;

        @SuppressWarnings("deprecation")
        @Override
        public Object invoke(Object proxy, Method method, Object[] args) {
            this.method = method;
            return method.getName() + "|" + method.isAccessible() + "|" + (args == null);
        }
    }

    public static void main(String[] args) {
        ClassLoader loader = ProxyMethodCacheProbe.class.getClassLoader();
        Handler handler = new Handler();
        Handler secondHandler = new Handler();
        Parent first = (Parent) Proxy.newProxyInstance(loader, new Class<?>[] {Parent.class}, handler);
        Parent second = (Parent) Proxy.newProxyInstance(loader, new Class<?>[] {Parent.class}, secondHandler);
        Child child = (Child) Proxy.newProxyInstance(loader, new Class<?>[] {Child.class}, handler);

        System.out.println(first.get());
        Method cached = handler.method;
        cached.setAccessible(true);
        System.out.println(second.get());
        System.out.println("same-class=" + (cached == secondHandler.method));
        System.out.println(child.get());
        Method childMethod = handler.method;
        System.out.println("separate-class=" + (cached != childMethod) + "|"
                + cached.equals(childMethod) + "|" + (childMethod.getDeclaringClass() == Parent.class));
        System.out.println(first.other());
        System.out.println("separate-member=" + (cached != handler.method));
        cached.setAccessible(false);
        System.out.println(first.get());
        System.out.println("same-method=" + (cached == handler.method));
    }
}
