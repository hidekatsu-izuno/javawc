import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

public final class DefinedHierarchyProbe {
    private static final class Loader extends ClassLoader {
        @Override
        protected Class<?> findClass(String name) throws ClassNotFoundException {
            try (InputStream source = DefinedHierarchyProbe.class.getResourceAsStream("/" + name + ".bin")) {
                if (source == null) throw new ClassNotFoundException(name);
                ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                byte[] buffer = new byte[4096];
                int count;
                while ((count = source.read(buffer)) != -1) bytes.write(buffer, 0, count);
                byte[] classfile = bytes.toByteArray();
                return defineClass(name, classfile, 0, classfile.length);
            } catch (IOException failure) {
                throw new ClassNotFoundException(name, failure);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        Class<?> child = new Loader().loadClass("DefinedHierarchyChild");
        Class<?> parent = child.getSuperclass();
        Method count = parent.getMethod("count");
        Method initializations = parent.getMethod("initializations");
        System.out.println("early parent:" + count.invoke(null) + ":" + initializations.invoke(null));

        Object parentObject = parent.getConstructor().newInstance();
        Object childObject = child.getConstructor(String.class).newInstance("wc");
        System.out.println("inherited:" + child.getMethod("inherited").invoke(childObject)
                + ":" + (child.getMethod("parentType").invoke(childObject) == parent));
        System.out.println("dispatch:" + parent.getMethod("greet").invoke(childObject)
                + ":" + parent.getMethod("callVirtual").invoke(childObject)
                + ":" + child.getMethod("callParent").invoke(childObject));
        Method call = child.getMethod("call", parent);
        System.out.println("typed calls:" + call.invoke(childObject, parentObject)
                + ":" + call.invoke(childObject, childObject));
        System.out.println("default:" + child.getMethod("callDefault").invoke(childObject));
        System.out.println("shared statics:" + count.invoke(null) + ":" + initializations.invoke(null)
                + ":" + child.getMethod("countFromChild").invoke(childObject));

        StringBuilder shared = new StringBuilder("retained");
        child.getMethod("retainFromChild", Object.class).invoke(childObject, shared);
        System.gc();
        System.out.println("identity:" + (parent.getMethod("retained").invoke(null) == shared)
                + ":" + (childObject.getClass() == child) + ":" + parent.isInstance(childObject));

        Class<?> foreignChild = new Loader().loadClass("DefinedHierarchyChild");
        Object foreignObject = foreignChild.getConstructor(String.class).newInstance("foreign");
        Class<?> foreignParent = foreignChild.getSuperclass();
        Method recognizes = child.getMethod("recognizes", Object.class);
        System.out.println("separate loaders:" + recognizes.invoke(childObject, childObject)
                + ":" + recognizes.invoke(childObject, foreignObject)
                + ":" + count.invoke(null) + ":" + foreignParent.getMethod("count").invoke(null)
                + ":" + (foreignParent.getMethod("retained").invoke(null) == null));

        Class<?> sibling = child.getClassLoader().loadClass("DefinedHierarchyParent$Sibling");
        Object siblingObject = sibling.getConstructor().newInstance();
        Method callReference = child.getMethod("callReference", parent, StringBuilder.class, int.class);
        StringBuilder output = new StringBuilder();
        Object result = callReference.invoke(childObject, siblingObject, output, 25);
        System.out.println("separate image dispatch:" + call.invoke(childObject, siblingObject)
                + ":" + (result == output) + ":" + output);
        RuntimeException failure = new IllegalStateException("sibling body");
        try {
            child.getMethod("callFailure", parent, RuntimeException.class)
                    .invoke(childObject, siblingObject, failure);
            throw new AssertionError("expected InvocationTargetException");
        } catch (InvocationTargetException expected) {
            System.out.println("separate image exception:" + (expected.getCause() == failure)
                    + ":" + child.getMethod("catchFailure", parent, RuntimeException.class)
                            .invoke(childObject, siblingObject, failure));
        }
    }
}
