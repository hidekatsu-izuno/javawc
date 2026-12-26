import java.lang.annotation.*;
import java.lang.reflect.*;
import java.util.*;
import jakarta.nosql.*;

public class NoSqlApiProbe {
    // Replaced with every public type from the reference JAR by the test.
    static Class<?>[] types = { /* PUBLIC_TYPES */ };

    @MappedSuperclass
    static class Base {
        @Id("key") String id;
    }

    @Entity @Inheritance @DiscriminatorColumn("kind")
    static class Animal extends Base {}

    @Entity @DiscriminatorValue("dog")
    static class Dog extends Animal {
        @Column(value="address", udt="location") Address address;
        Dog(@Id("key") String id, @Column("address") Address address) {
            this.id = id;
            this.address = address;
        }
    }

    @Embeddable(Embeddable.EmbeddableType.GROUPING)
    static class Address {}

    private static void checkMappingMetadata() throws Exception {
        Class<?> animal = Dog.class.getSuperclass();
        Class<?> base = animal.getSuperclass();
        var parameters = Dog.class.getDeclaredConstructor(String.class, Address.class).getParameters();
        var field = Dog.class.getDeclaredField("address");
        System.out.println("mapping " + base.isAnnotationPresent(MappedSuperclass.class)
                + " " + base.getDeclaredField("id").getAnnotation(Id.class).value()
                + " " + animal.isAnnotationPresent(Inheritance.class)
                + " " + animal.getAnnotation(DiscriminatorColumn.class).value()
                + " " + Dog.class.getAnnotation(DiscriminatorValue.class).value()
                + " " + field.getType().getAnnotation(Embeddable.class).value()
                + " " + field.getAnnotation(Column.class).udt()
                + " " + parameters[0].getAnnotation(Id.class).value()
                + " " + parameters[1].getAnnotation(Column.class).value());
    }

    public static void main(String[] args) throws Exception {
        checkMappingMetadata();
        for (Class<?> type : types) {
            String name = type.getName();
            System.out.println("type " + name + " " + type.getModifiers() + " "
                    + type.getGenericSuperclass() + " " + Arrays.toString(type.getGenericInterfaces())
                    + " " + Arrays.toString(type.getTypeParameters()) + " " + type.getDeclaringClass());
            for (Annotation a : type.getDeclaredAnnotations()) {
                String value = "";
                if (a instanceof Target target) value = Arrays.toString(target.value());
                if (a instanceof Retention retention) value = retention.value().name();
                System.out.println("annotation " + name + " " + a.annotationType().getName() + " " + value);
            }
            for (Class<?> child : type.getDeclaredClasses())
                if (Modifier.isPublic(child.getModifiers()))
                    System.out.println("nested " + name + " " + child.getName());
            for (Field f : type.getDeclaredFields())
                if (Modifier.isPublic(f.getModifiers()))
                    System.out.println("field " + f.toGenericString() + " " + f.get(null));
            for (Constructor<?> c : type.getDeclaredConstructors())
                if (Modifier.isPublic(c.getModifiers()))
                    System.out.println("constructor " + c.toGenericString());
            for (Method m : type.getDeclaredMethods())
                if (Modifier.isPublic(m.getModifiers()))
                    System.out.println("method " + m.toGenericString() + " " + m.getDefaultValue());
        }
        var cause = new IllegalArgumentException("cause");
        for (NoSQLException error : new NoSQLException[]{new NoSQLException(), new NoSQLException("message"),
                new NoSQLException(cause), new NoSQLException("message", cause), new MappingException("message"),
                new MappingException(cause), new MappingException("message", cause)})
            System.out.println("exception " + error.getClass().getName() + " " + error.getMessage()
                    + " " + (error.getCause() == cause));
        for (var value : Embeddable.EmbeddableType.values())
            if (Embeddable.EmbeddableType.valueOf(value.name()) != value) throw new AssertionError(value);
    }
}
