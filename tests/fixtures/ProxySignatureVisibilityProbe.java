import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.Proxy;

public final class ProxySignatureVisibilityProbe {
    static final class Loader extends ClassLoader {
        final ClassLoader declaring;
        Loader(ClassLoader declaring) { this.declaring = declaring; }
        @Override protected Class<?> findClass(String name) throws ClassNotFoundException {
            if (declaring != null && name.equals("ProxySignatureInterface")) return declaring.loadClass(name);
            try (InputStream in = ProxySignatureVisibilityProbe.class.getResourceAsStream("/" + name + ".bin")) {
                if (in == null) throw new ClassNotFoundException(name);
                byte[] bytes = in.readAllBytes();
                return defineClass(name, bytes, 0, bytes.length);
            } catch (IOException failure) {
                throw new ClassNotFoundException(name, failure);
            }
        }
    }
    public static void main(String[] args) throws Exception {
        Loader declaring = new Loader(null);
        Loader requester = new Loader(declaring);
        Class<?> left = Class.forName("ProxySignatureValue", false, declaring);
        Class<?> right = Class.forName("ProxySignatureValue", false, requester);
        Class<?> type = Class.forName("ProxySignatureInterface", false, declaring);
        System.out.println("distinct:" + (left != right));
        try {
            Proxy.newProxyInstance(requester, new Class<?>[]{type}, (p, m, a) -> null);
            throw new AssertionError("invisible signature type was accepted");
        } catch (IllegalArgumentException expected) {
            System.out.println("rejected-signature");
        }
        Object good = Proxy.newProxyInstance(declaring, new Class<?>[]{type}, (p, m, a) -> null);
        System.out.println("accepted:" + (good.getClass().getInterfaces()[0] == type));
        Class<?> a = Class.forName("ProxyReturnInt", false, declaring);
        Class<?> b = Class.forName("ProxyReturnLong", false, declaring);
        try {
            Proxy.newProxyInstance(declaring, new Class<?>[]{a,b}, (p,m,arguments) -> null);
            throw new AssertionError("incompatible return types were accepted");
        } catch (IllegalArgumentException expected) {
            System.out.println("rejected-returns");
        }
    }
}
class ProxySignatureValue {}
interface ProxyReturnInt { int test(); }
interface ProxyReturnLong { long test(); }
