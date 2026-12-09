import java.lang.annotation.ElementType;
import java.lang.annotation.Repeatable;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.lang.reflect.AnnotatedElement;
import java.lang.reflect.AnnotatedParameterizedType;
import java.lang.reflect.AnnotatedType;
import java.lang.reflect.Constructor;
import java.lang.reflect.Executable;
import java.lang.reflect.Method;
import java.lang.reflect.ParameterizedType;
import java.lang.reflect.TypeVariable;

public class AnnotatedReceiverProbe<@AnnotatedReceiverProbe.Mark("class")
        @AnnotatedReceiverProbe.Mark("repeat") @AnnotatedReceiverProbe.Hidden T> {
    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.TYPE_USE, ElementType.TYPE_PARAMETER})
    @Repeatable(Marks.class)
    @interface Mark { String value(); }

    @Retention(RetentionPolicy.RUNTIME)
    @Target({ElementType.TYPE_USE, ElementType.TYPE_PARAMETER})
    @interface Marks { Mark[] value(); }

    @Retention(RetentionPolicy.CLASS)
    @Target(ElementType.TYPE_PARAMETER)
    @interface Hidden {}

    public <@Mark("method") M> void method(
            @Mark("receiver") AnnotatedReceiverProbe<@Mark("receiver argument") T> this) {}

    public class Inner<U> {
        public <@Mark("constructor parameter") C> Inner(
                @Mark("constructor receiver") AnnotatedReceiverProbe<@Mark("constructor argument") T>
                        AnnotatedReceiverProbe.this) {}

        public void nested(@Mark("owner") AnnotatedReceiverProbe<@Mark("owner argument") T>
                .@Mark("inner") Inner<@Mark("inner argument") U> this) {}
    }

    public class Shadow<T> {
        public <T> void shadowed() {}
    }

    public static class Static<T> {
        public void instance() {}
    }

    static void print(AnnotatedElement element) {
        Mark mark = element.getDeclaredAnnotation(Mark.class);
        System.out.println(mark == null ? "-" : mark.value());
    }

    static void printTypeVariableDeclaration(ParameterizedType type, Class<?> expected) {
        TypeVariable<?> variable = (TypeVariable<?>) type.getActualTypeArguments()[0];
        System.out.println(variable.getGenericDeclaration() == expected);
    }

    public static void main(String[] args) throws Exception {
        Class<?> owner = AnnotatedReceiverProbe.class;
        TypeVariable<?> formal = owner.getTypeParameters()[0];
        System.out.println(formal.getDeclaredAnnotations().length);
        System.out.println(formal.isAnnotationPresent(Marks.class));
        System.out.println(formal.isAnnotationPresent(Hidden.class));
        System.out.println(formal.getAnnotation(Mark.class) == null);
        for (Mark mark : formal.getAnnotationsByType(Mark.class)) System.out.println(mark.value());
        Mark[] copy = formal.getDeclaredAnnotationsByType(Mark.class);
        copy[0] = null;
        System.out.println(formal.getDeclaredAnnotationsByType(Mark.class)[0].value());
        try {
            formal.getAnnotation(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null annotation class");
        }

        Method method = owner.getMethod("method");
        print(method.getTypeParameters()[0]);
        AnnotatedParameterizedType receiver = (AnnotatedParameterizedType) method.getAnnotatedReceiverType();
        print(receiver);
        print(receiver.getAnnotatedActualTypeArguments()[0]);
        printTypeVariableDeclaration((ParameterizedType) receiver.getType(), owner);

        Class<?> inner = AnnotatedReceiverProbe.Inner.class;
        Constructor<?> constructor = inner.getConstructor(owner);
        print(constructor.getTypeParameters()[0]);
        AnnotatedParameterizedType constructorReceiver = (AnnotatedParameterizedType)
                ((Executable) constructor).getAnnotatedReceiverType();
        print(constructorReceiver);
        print(constructorReceiver.getAnnotatedActualTypeArguments()[0]);

        AnnotatedParameterizedType nested = (AnnotatedParameterizedType)
                inner.getMethod("nested").getAnnotatedReceiverType();
        print(nested);
        print(nested.getAnnotatedActualTypeArguments()[0]);
        if (args.length != 0) {
            Method getOwner = AnnotatedType.class.getMethod("getAnnotatedOwnerType");
            AnnotatedParameterizedType annotatedOwner = (AnnotatedParameterizedType) getOwner.invoke(nested);
            print(annotatedOwner);
            print(annotatedOwner.getAnnotatedActualTypeArguments()[0]);
        }

        Class<?> shadow = AnnotatedReceiverProbe.Shadow.class;
        ParameterizedType shadowed = (ParameterizedType) shadow.getMethod("shadowed")
                .getAnnotatedReceiverType().getType();
        printTypeVariableDeclaration(shadowed, shadow);
        printTypeVariableDeclaration((ParameterizedType) shadowed.getOwnerType(), owner);

        AnnotatedType instance = Static.class.getMethod("instance").getAnnotatedReceiverType();
        System.out.println(instance.getAnnotations().length);
        System.out.println(((ParameterizedType) instance.getType()).getOwnerType() == owner);
        System.out.println(Static.class.getConstructor().getAnnotatedReceiverType() == null);
        System.out.println(owner.getConstructor().getAnnotatedReceiverType() == null);
        System.out.println(owner.getMethod("main", String[].class).getAnnotatedReceiverType() == null);
        class Local {}
        System.out.println(Local.class.getDeclaredConstructors()[0].getAnnotatedReceiverType() == null);
        Object anonymous = new Object() {};
        System.out.println(anonymous.getClass().getDeclaredConstructors()[0].getAnnotatedReceiverType() == null);
    }
}
