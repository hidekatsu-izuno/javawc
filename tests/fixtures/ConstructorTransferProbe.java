package constructortransfer;

import java.io.InputStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationTargetException;

public final class ConstructorTransferProbe {
    public interface Access {
        Object create(Constructor<?> constructor, Object... args) throws Exception;
        boolean enable(Constructor<?> constructor);
        Constructor<?> builder() throws Exception;
    }

    public static final class Item {
        final long value;

        private Item(long value) {
            if (value < 0) throw new IllegalStateException("negative");
            this.value = value;
        }
    }

    private static final class Loader extends ClassLoader {
        Access loadBody() throws Exception {
            try (InputStream in = ConstructorTransferProbe.class.getResourceAsStream("/constructor.bin")) {
                byte[] bytes = in.readAllBytes();
                return (Access) defineClass(null, bytes, 0, bytes.length).getConstructor().newInstance();
            }
        }
    }

    public static void main(String[] args) throws Exception {
        Access remote = new Loader().loadBody();
        Constructor<StringBuilder> text = StringBuilder.class.getConstructor(String.class);
        StringBuilder result = (StringBuilder) remote.create(text, "from");
        System.out.println(result.append(" archive").toString());
        Constructor<?> capacity = remote.builder();
        StringBuilder other = (StringBuilder) capacity.newInstance((byte) 7);
        System.out.println(other.append("from body").toString());
        try {
            remote.create(text, 1);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("wrong type");
        }
        try {
            remote.create(text, (Object) null);
            throw new AssertionError();
        } catch (InvocationTargetException expected) {
            System.out.println(expected.getCause().getClass().getName());
        }
        Constructor<Item> item = Item.class.getDeclaredConstructor(long.class);
        try {
            remote.create(item, 1);
            throw new AssertionError();
        } catch (IllegalAccessException expected) {
            System.out.println("private");
        }
        System.out.println("enabled " + remote.enable(item));

        System.out.println(((Item) remote.create(item, 23)).value);
        try {
            remote.create(item, -1);
            throw new AssertionError();
        } catch (InvocationTargetException expected) {
            System.out.println(expected.getCause().getMessage());
        }
        Constructor<?> base = java.util.AbstractList.class.getDeclaredConstructor();
        boolean opened = remote.enable(base);
        System.out.println("opened " + opened);
        if (opened) {
            try {
                remote.create(base);
                throw new AssertionError();
            } catch (InstantiationException expected) {
                System.out.println("abstract");
            }
        }
    }
}
