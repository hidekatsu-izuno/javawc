import jakarta.ws.rs.core.GenericType;
import jakarta.ws.rs.core.GenericEntity;
import java.lang.reflect.Type;
import java.util.ArrayList;
import java.util.List;

public class RestGenericProbe {
    static class Indirect<A,B> extends GenericType<B> {}
    static class Names extends Indirect<Integer, List<String>> {}
    @SuppressWarnings("rawtypes")
    static class Missing extends GenericType {}

    public static void main(String[] args) {
        GenericType<List<String>> token = new GenericType<List<String>>() {};
        GenericType<?> captured = new Names();
        System.out.println(token);
        System.out.println(token.equals(captured) + ":" + (token.hashCode() == captured.hashCode()));
        System.out.println(token.getRawType() == List.class);
        System.out.println(token.equals(new GenericType<Object>(token.getType())));
        System.out.println(new GenericType<List<String>[][]>() {}.getRawType() == List[][].class);
        List<String> names = new ArrayList<>();
        names.add("alpha");
        GenericEntity<List<String>> entity = new GenericEntity<List<String>>(names) {};
        GenericEntity<?> explicit = new GenericEntity<>(names, token.getType());
        System.out.println(entity);
        System.out.println(entity.equals(explicit) + ":" + (entity.hashCode() == explicit.hashCode()));
        System.out.println((entity.getEntity() == names) + ":" + (entity.getRawType() == ArrayList.class));
        System.out.println(GenericType.forInstance(entity).equals(token));
        System.out.println(GenericType.forInstance("text").getType() == String.class);
        System.out.println(GenericType.forInstance(null) == null);
        try {
            new GenericEntity<>("text", token.getType());
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("incompatible");
        }
        try {
            new GenericType<Object>((Type) null);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("null");
        }
        try {
            new Missing();
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("raw");
        }
    }
}
