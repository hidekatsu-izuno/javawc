import java.io.*;
import java.io.ObjectInputFilter.Config;
import java.util.function.BinaryOperator;

public class SerialFactoryProbe {
    static final ObjectInputFilter global = Config.createFilter("maxarray=1");
    static final ObjectInputFilter local = Config.createFilter("maxarray=0;!*");

    static class Factory implements BinaryOperator<ObjectInputFilter> {
        public ObjectInputFilter apply(ObjectInputFilter current, ObjectInputFilter requested) {
            System.out.println((current == null) + "/" + (current == global) + "/"
                    + (requested == global) + "/" + (requested == local));
            if (current == null) return requested;
            if (requested == null) return current;
            return ObjectInputFilter.merge(current, requested);
        }
    }

    static void install(BinaryOperator<ObjectInputFilter> factory) {
        try {
            Config.setSerialFilterFactory(factory);
            System.out.println(Config.getSerialFilterFactory() == factory);
        } catch (NullPointerException | IllegalStateException e) {
            System.out.println(e);
        }
    }

    public static void main(String[] args) throws Exception {
        var builtin = Config.getSerialFilterFactory();
        System.out.println(builtin);
        System.out.println(builtin == Config.getSerialFilterFactory());
        System.out.println(builtin.apply(local, global) == global);
        System.out.println(builtin.apply(global, null) == null);
        install(null);
        Config.setSerialFilter(global);
        install(new Factory());
        install(builtin);
        var bytes = new ByteArrayOutputStream();
        try (var out = new ObjectOutputStream(bytes)) {
            out.writeObject(new int[]{5});
        }
        for (ObjectInputFilter requested : new ObjectInputFilter[] {null, local}) {
            try (var in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
                System.out.println(in.getObjectInputFilter() == global);
                in.setObjectInputFilter(requested);
                System.out.println(in.getObjectInputFilter());
                System.out.println(((int[]) in.readObject())[0]);
            } catch (InvalidClassException e) {
                System.out.println("rejected");
            }
        }
    }
}
