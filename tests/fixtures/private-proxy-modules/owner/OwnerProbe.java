package proxy.owner;

import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Modifier;
import java.lang.reflect.Proxy;
import proxy.peer.api.Visible;
import proxy.peer.limited.Qualified;

public final class OwnerProbe {
    protected interface Nested {
        int call();
    }

    private static final InvocationHandler HANDLER = (receiver, method, arguments) -> 17;

    public static void main(String[] args) throws Exception {
        Module owner = OwnerProbe.class.getModule();
        Module base = Object.class.getModule();
        ClassLoader loader = OwnerProbe.class.getClassLoader();
        String pkg = OwnerProbe.class.getPackageName();
        Class<?> closed = Class.forName("proxy.peer.closed.Closed", false, loader);
        Class<?> unreadable = Class.forName("proxy.unreadable.api.Unreadable", false, loader);
        Class<?> late;
        try (InputStream bytes = OwnerProbe.class.getResourceAsStream("LateLocal.bin")) {
            late = MethodHandles.lookup().defineClass(bytes.readAllBytes());
        }

        System.out.println("initial " + owner.isOpen(pkg, base));
        attempt("prelinked closed", loader, new Class<?>[] {Local.class, closed}, false);
        attempt("late closed", loader, new Class<?>[] {late, closed}, true);
        attempt("prelinked unreadable", loader, new Class<?>[] {Local.class, unreadable}, false);
        attempt("late unreadable", loader, new Class<?>[] {late, unreadable}, true);
        attempt("prelinked order", loader, new Class<?>[] {unreadable, Local.class, closed}, false);
        attempt("late order", loader, new Class<?>[] {closed, late, unreadable}, true);
        System.out.println("after checks " + owner.isOpen(pkg, base));

        Class<?>[] interfaces = {Local.class, Visible.class, Qualified.class};
        Object first = Proxy.newProxyInstance(loader, interfaces, HANDLER);
        Object second = Proxy.newProxyInstance(loader, new Class<?>[] {late, Visible.class}, HANDLER);
        System.out.println("accepted " + (((Local) first).call() == 17)
                + ":" + (((Visible) second).call() == 17)
                + ":" + (first.getClass() == Proxy.getProxyClass(loader, interfaces))
                + ":" + (first.getClass().getModule() == owner)
                + ":" + (second.getClass().getModule() == owner)
                + ":" + (!Modifier.isPublic(second.getClass().getModifiers())));
        System.out.println("opened " + owner.isOpen(pkg, base)
                + ":" + owner.isExported(pkg, base)
                + ":" + owner.isOpen(pkg)
                + ":" + owner.isOpen(pkg, Visible.class.getModule()));
        System.out.println("reads " + owner.canRead(owner)
                + ":" + owner.canRead(Visible.class.getModule())
                + ":" + owner.canRead(unreadable.getModule()));
        Class<?> nested = Proxy.getProxyClass(loader, Nested.class);
        System.out.println("nested " + !Modifier.isPublic(nested.getModifiers())
                + ":" + (nested.getModule() == owner)
                + ":" + nested.getPackageName().equals(pkg));
        attempt("nested wrong loader", new ClassLoader(loader) {}, new Class<?>[] {Nested.class}, true);
    }

    private static void attempt(String label, ClassLoader loader, Class<?>[] interfaces, boolean create) {
        try {
            if (create) {
                Proxy.newProxyInstance(loader, interfaces, HANDLER);
            } else {
                Proxy.getProxyClass(loader, interfaces);
            }
            System.out.println(label + " accepted");
        } catch (IllegalArgumentException expected) {
            System.out.println(label + " rejected " + expected.getMessage());
        }
    }
}
