import java.lang.reflect.Modifier;
import java.lang.reflect.Proxy;

public final class LegacyProxyAccessProbe {
    protected interface Nested { int call(); }
    interface PackageType { int call(); }

    public static void main(String[] args) {
        ClassLoader loader = Nested.class.getClassLoader();
        Class<?>[] interfaces = {Nested.class};
        Nested proxy = (Nested) Proxy.newProxyInstance(loader, interfaces, (receiver, method, values) -> 17);
        System.out.println(!Modifier.isPublic(proxy.getClass().getModifiers()));
        System.out.println(proxy.call());
        System.out.println(proxy.getClass() == Proxy.getProxyClass(loader, interfaces));
        try {
            Proxy.getProxyClass(new ClassLoader(loader) {}, interfaces);
            System.out.println("protected allowed");
        } catch (IllegalArgumentException expected) {
            System.out.println("wrong loader rejected");
        }
        try {
            Proxy.getProxyClass(new ClassLoader(loader) {}, PackageType.class);
            throw new AssertionError("package-private interface accepted");
        } catch (IllegalAccessError expected) {
            System.out.println("package-private linkage error");
        }
    }
}
