import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;

public final class LinkedHierarchyProbe {
    private static final class Loader extends ClassLoader {
        @Override
        protected Class<?> findClass(String name) throws ClassNotFoundException {
            try (InputStream source = LinkedHierarchyProbe.class.getResourceAsStream("/" + name + ".bin")) {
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

    private static String call(DefinedHierarchyParent receiver) {
        return receiver.greet();
    }

    public static void main(String[] args) throws Exception {
        Class<DefinedHierarchyParent> parent = DefinedHierarchyParent.class;
        System.out.println("early parent:" + DefinedHierarchyParent.count() + ":"
                + DefinedHierarchyParent.initializations());
        DefinedHierarchyParent parentObject = new DefinedHierarchyParent();
        Loader loader = new Loader();
        Class<?> child = loader.loadClass("DefinedHierarchyChild");
        DefinedHierarchyParent childObject = (DefinedHierarchyParent)
                child.getConstructor(String.class).newInstance("wc");
        System.out.println("inheritance:" + (child.getSuperclass() == parent)
                + ":" + (childObject.getClass() == child) + ":" + childObject.inherited());
        System.out.println("mirror from child:" + (child.getMethod("parentType").invoke(childObject) == parent));
        System.out.println("archive dispatch:" + call(parentObject) + ":" + call(childObject)
                + ":" + parent.getMethod("greet").invoke(childObject));
        System.out.println("dynamic dispatch:" + child.getMethod("call", parent).invoke(childObject, parentObject)
                + ":" + child.getMethod("callParent").invoke(childObject));
        System.out.println("default:" + child.getMethod("callDefault").invoke(childObject));
        System.out.println("shared statics:" + DefinedHierarchyParent.count()
                + ":" + child.getMethod("countFromChild").invoke(childObject)
                + ":" + DefinedHierarchyParent.initializations());

        StringBuilder output = new StringBuilder("state");
        child.getMethod("retainFromChild", Object.class).invoke(childObject, output);
        System.out.println("shared reference:" + (DefinedHierarchyParent.retained() == output));

        Class<?> sibling = loader.loadClass("DefinedHierarchyParent$Sibling");
        DefinedHierarchyParent siblingObject = (DefinedHierarchyParent) sibling.getConstructor().newInstance();
        StringBuilder dispatch = new StringBuilder();
        System.out.println("later subclass:" + call(siblingObject)
                + ":" + (siblingObject.extend(dispatch, 25) == dispatch) + ":" + dispatch);
        RuntimeException failure = new IllegalStateException("sibling body");
        try {
            siblingObject.fail(failure);
            throw new AssertionError("expected the original failure");
        } catch (RuntimeException received) {
            System.out.println("caught across archive:" + (received == failure));
        }
    }
}
