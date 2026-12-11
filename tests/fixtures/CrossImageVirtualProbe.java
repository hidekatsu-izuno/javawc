package imagetypes;

import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.lang.reflect.InvocationTargetException;
import java.util.ArrayList;
import java.util.LinkedList;
import java.util.List;

public final class CrossImageVirtualProbe {
    public static final class Body {
        public static String update(List<String> values) {
            String first = values.set(0, "updated");
            values.add("from hidden class");
            return first + ":" + values.size();
        }

        public static Object create() {
            var values = new LinkedList<String>();
            values.add("from hidden class");
            return values;
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] classfile;
        try (InputStream input = CrossImageVirtualProbe.class.getResourceAsStream("/image-virtual.bin")) {
            classfile = input.readAllBytes();
        }
        var body = MethodHandles.lookup().defineHiddenClass(classfile, false).lookupClass();
        var values = new ArrayList<String>();
        values.add("original");
        try {
            System.out.println("called inside hidden class:" + body.getMethod("update", List.class).invoke(null, values));
        } catch (InvocationTargetException failure) {
            System.out.println("hidden call failed:" + failure.getCause().getClass().getName());
        }
        System.out.println("archive list:" + values);
        @SuppressWarnings("unchecked")
        List<String> created = (List<String>) body.getMethod("create").invoke(null);
        System.out.println("called inside archive:" + created.get(0) + ":" + created.add("from archive")
                + ":" + created.size() + ":" + created.get(1));
        System.out.println("as Object:" + ((Object) created).toString());
        try {
            created.get(8);
        } catch (IndexOutOfBoundsException failure) {
            System.out.println("exception:" + failure.getClass().getName());
        }
    }
}
