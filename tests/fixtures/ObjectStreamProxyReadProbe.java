import java.io.*;
import java.lang.reflect.*;

public class ObjectStreamProxyReadProbe {
    interface Left { String get(); }
    public interface Right { String echo(String value); }
    static class Handler implements InvocationHandler, Serializable {
        private static final long serialVersionUID = 3L;
        Object owner;
        final String name;
        Handler(String name) { this.name = name; }
        public Object invoke(Object proxy, Method method, Object[] args) {
            if (owner != proxy) throw new AssertionError();
            return method.getName().equals("get") ? name : name + args[0];
        }
    }

    static Object create(String name) {
        Handler handler = new Handler(name);
        Object proxy = Proxy.newProxyInstance(Left.class.getClassLoader(),
                new Class<?>[]{Left.class, Right.class}, handler);
        handler.owner = proxy;
        return proxy;
    }

    static class InvalidHandlerInput extends ObjectInputStream {
        InvalidHandlerInput(InputStream in) throws IOException {
            super(in);
            enableResolveObject(true);
        }

        protected Object resolveObject(Object value) {
            return value instanceof Handler ? "not an invocation handler" : value;
        }
    }

    static class Output extends ObjectOutputStream {
        Output(OutputStream out) throws IOException { super(out); }
        protected void annotateProxyClass(Class<?> type) throws IOException {
            writeUTF("annotation");
            writeObject("metadata");
        }
    }

    static class Input extends ObjectInputStream {
        final boolean reject;
        Input(InputStream in, boolean reject) throws IOException { super(in); this.reject = reject; }
        protected Class<?> resolveProxyClass(String[] interfaces)
                throws IOException, ClassNotFoundException {
            if (reject) return String.class;
            System.out.println(interfaces.getClass() == String[].class);
            System.out.println(interfaces.length + "/" + interfaces[0] + "/" + interfaces[1]);
            System.out.println(readUTF() + "/" + readObject());
            return super.resolveProxyClass(interfaces);
        }
    }

    public static void main(String[] args) throws Exception {
        String mode = args[0];
        if ("write".equals(mode)) {
            Object first = create("first");
            Object second = create("second");
            ObjectOutputStream out = new Output(System.out);
            out.writeObject(first);
            out.writeObject(second);
            out.writeObject(first);
            out.writeObject(first.getClass());
            out.writeObject("metadata");
            out.flush();
            return;
        }
        if ("invalid-handler".equals(mode)) {
            try {
                new InvalidHandlerInput(System.in).readObject();
                throw new AssertionError();
            } catch (ClassCastException expected) {
                System.out.println(expected.getClass().getName());
            }
            return;
        }
        if ("reject".equals(mode)) {
            try {
                new Input(System.in, true).readObject();
                throw new AssertionError();
            } catch (InvalidClassException e) {
                System.out.println(e.getMessage());
            }
            return;
        }
        ObjectInputStream in = "default".equals(mode)
                ? new ObjectInputStream(System.in) : new Input(System.in, false);
        Object first = in.readObject();
        Object second = in.readObject();
        System.out.println(Proxy.isProxyClass(first.getClass()));
        ObjectStreamClass descriptor = ObjectStreamClass.lookup(first.getClass());
        System.out.println(descriptor == ObjectStreamClass.lookupAny(first.getClass()));
        System.out.println(descriptor.getSerialVersionUID() + "/" + descriptor.getFields().length);
        System.out.println(((Left)first).get() + "/" + ((Right)second).echo("!"));
        System.out.println(Proxy.getInvocationHandler(first) instanceof Handler);
        System.out.println(first.getClass() == second.getClass());
        System.out.println(first == in.readObject());
        System.out.println(first.getClass() == in.readObject());
        System.out.println(in.readObject());
    }
}
