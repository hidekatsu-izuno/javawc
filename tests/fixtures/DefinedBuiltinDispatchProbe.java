package imagedispatch;

import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.util.AbstractList;
import java.util.List;
import java.util.function.Supplier;

public final class DefinedBuiltinDispatchProbe {
    public interface Label extends Supplier<String> {
        @Override
        default String get() {
            return "label:" + ((List<?>) this).size();
        }
    }

    public static class Parent extends AbstractList<String> {
        public static int calls;

        @Override
        public String get(int index) {
            return "parent";
        }

        @Override
        public int size() {
            return 1;
        }
    }

    public static final class ArchiveList extends AbstractList<String> {
        @Override
        public String get(int index) {
            return "archive";
        }

        @Override
        public int size() {
            return 1;
        }
    }

    public static final class Body extends Parent implements Label {
        private static int updates;
        private String value = "initial";

        @Override
        public String get(int index) {
            calls++;
            if (index != 0) {
                throw new IndexOutOfBoundsException("remote index:" + index);
            }
            return value;
        }

        @Override
        public boolean add(String newValue) {
            value = newValue;
            updates++;
            return true;
        }

        @Override
        public int size() {
            return 2;
        }

        @Override
        public int hashCode() {
            return 100 + updates;
        }

        @Override
        public String toString() {
            return "body:" + value + ":" + updates;
        }

        public static int updates() {
            return updates;
        }

        public static String inspect(List<String> list) {
            return list.get(0) + ":" + list.size();
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes;
        try (InputStream input = DefinedBuiltinDispatchProbe.class.getResourceAsStream("/dispatch-body.bin")) {
            bytes = input.readAllBytes();
        }
        Class<?> type = MethodHandles.lookup().defineHiddenClass(bytes, false).lookupClass();
        Parent parent = (Parent) type.getConstructor().newInstance();
        List<String> list = parent;
        AbstractList<String> abstractList = parent;
        System.out.println("interface:" + list.get(0) + ":" + list.add("changed"));
        System.out.println("abstract class:" + abstractList.get(0) + ":" + abstractList.size());
        System.out.println("object:" + ((Object) parent).toString());
        System.out.println("inherited symbolic owner:" + parent.hashCode());
        Supplier<?> supplier = (Supplier<?>) parent;
        System.out.println("default method:" + supplier.get());
        try {
            list.get(3);
        } catch (IndexOutOfBoundsException expected) {
            System.out.println("exception:" + expected.getMessage());
        }
        System.out.println("shared statics:" + Parent.calls + ":" + type.getMethod("updates").invoke(null));
        System.out.println("archive receiver:" + type.getMethod("inspect", List.class)
                .invoke(null, new ArchiveList()));
    }
}
