import jakarta.enterprise.util.*;
import jakarta.enterprise.context.*;
import jakarta.enterprise.inject.*;
import jakarta.enterprise.inject.literal.*;
import jakarta.inject.Named;
import java.util.*;
import java.lang.annotation.*;

@Named("blue")
public class CdiLiteralProbe {
    @Retention(RetentionPolicy.RUNTIME)
    public @interface Region { String value(); }
    public static final class Local extends AnnotationLiteral<Region> implements Region {
        private final String name;
        Local(String name) { this.name = name; }
        public String value() { return name; }
    }
    public @interface Strings { String[] value(); }
    public @interface Nums { int[] value(); }
    public static class Texts extends AnnotationLiteral<Strings> implements Strings {
        public String[] value() { return new String[]{"A", "B"}; }
    }
    public static class Numbers extends AnnotationLiteral<Nums> implements Nums {
        public int[] value() { return new int[]{1, 2, 3}; }
    }
    public static void main(String[] args) {
        TypeLiteral<List<String>> type = new TypeLiteral<List<String>>(){};
        System.out.println(type.getType().getTypeName());
        System.out.println(type.getRawType().getName());
        System.out.println(type.equals(new TypeLiteral<List<String>>(){}));
        System.out.println(type.equals(new TypeLiteral<List<Integer>>(){}));
        System.out.println(type.hashCode() == type.getType().hashCode());
        System.out.println(new TypeLiteral<String>(){});
        System.out.println(new TypeLiteral<List<Integer>[]>(){}.getRawType().getName());
        System.out.println(Any.Literal.INSTANCE);
        System.out.println(Any.Literal.INSTANCE.equals(new Any.Literal()));
        System.out.println(Default.Literal.INSTANCE.equals(Any.Literal.INSTANCE));
        System.out.println(Nonbinding.Literal.INSTANCE.annotationType().getName());
        System.out.println(InjectLiteral.INSTANCE.annotationType().getName());
        System.out.println(NamedLiteral.INSTANCE.value().isEmpty());
        Named blue = NamedLiteral.of("blue");
        Named real = CdiLiteralProbe.class.getAnnotation(Named.class);
        System.out.println(blue);
        System.out.println(blue.equals(real));
        System.out.println(real.equals(blue));
        System.out.println(blue.hashCode() == real.hashCode());
        System.out.println(Initialized.Literal.APPLICATION.value() == ApplicationScoped.class);
        System.out.println(Initialized.Literal.of(ApplicationScoped.class).equals(Initialized.Literal.APPLICATION));
        System.out.println(Destroyed.Literal.CONVERSATION);
        System.out.println(BeforeDestroyed.Literal.SESSION.value() == SessionScoped.class);
        System.out.println(Typed.Literal.INSTANCE.value().length);
        Typed typed = Typed.Literal.of(new Class<?>[]{String.class, List.class});
        System.out.println(typed);
        System.out.println(typed.equals(Typed.Literal.of(new Class<?>[]{String.class,List.class})));
        Local x = new Local("east");
        System.out.println(x.annotationType() == Region.class);
        System.out.println(x);
        System.out.println(x.equals(new Local("east")));
        System.out.println(x.equals(new Local("west")));
        System.out.println(x.hashCode() == ((127 * "value".hashCode()) ^ "east".hashCode()));
        System.out.println(new Texts());
        System.out.println(new Numbers());
        System.out.println(new Numbers().equals(new Numbers()));
        System.out.println(new Numbers().hashCode());
    }
}
