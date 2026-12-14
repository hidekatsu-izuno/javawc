import java.io.*;
import java.lang.reflect.*;

public class ObjectStreamRuntimeProxyProbe {
    public interface Left { String get(); }
    public interface Right { String get(); }

    static final class Handler implements InvocationHandler, Serializable {
        private static final long serialVersionUID = 1L;

        public Object invoke(Object target, Method method, Object[] args) {
            return method.getDeclaringClass().getName();
        }
    }

    static final class Output extends ObjectOutputStream {
        Output(OutputStream out) throws IOException { super(out); }

        protected void annotateProxyClass(Class<?> type) throws IOException {
            writeInt(0x11223344);
            writeObject("runtime");
            super.annotateProxyClass(type);
        }
    }

    public static void main(String[] args) throws Exception {
        if (args[0].equals("write")) {
            // The ordered interface list is unavailable at link time.
            int first = Integer.parseInt(args[1]);
            Class<?>[] types = new Class<?>[2];
            types[first] = Left.class;
            types[1 - first] = Right.class;
            Handler handler = new Handler();
            Object proxy = Proxy.newProxyInstance(Left.class.getClassLoader(), types, handler);
            ObjectOutputStream out = new Output(System.out);
            out.writeObject(proxy.getClass());
            out.writeObject(proxy);
            out.writeObject(proxy);
            out.writeObject(handler);
            out.writeObject("runtime");
            out.flush();
        } else {
            ObjectInputStream in = new ObjectInputStream(System.in);
            Class<?> type = (Class<?>) in.readObject();
            Object proxy = in.readObject();
            System.out.println(Proxy.isProxyClass(type));
            System.out.println(type == proxy.getClass());
            System.out.println(((Left) proxy).get());
            System.out.println(proxy == in.readObject());
            System.out.println(Proxy.getInvocationHandler(proxy) == in.readObject());
            System.out.println(in.readObject());
        }
    }
}
