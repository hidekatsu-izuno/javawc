import jakarta.enterprise.inject.build.compatible.spi.*;
import jakarta.enterprise.lang.model.AnnotationInfo;
import jakarta.enterprise.lang.model.AnnotationMember;
import jakarta.enterprise.lang.model.declarations.ClassInfo;
import jakarta.enterprise.lang.model.types.Type;
import java.lang.annotation.Annotation;

public class CdiBuildServicesProbe {
    public static class Low implements BuildServices, AnnotationBuilderFactory {
        public int getPriority() { return -7; }
        public AnnotationBuilderFactory annotationBuilderFactory() { return this; }
        public AnnotationBuilder create(Class<? extends Annotation> type) {
            System.out.println(getPriority());
            return new Builder();
        }
        public AnnotationBuilder create(ClassInfo info) { return new Builder(); }
    }
    public static class High extends Low {
        public int getPriority() { return 42; }
    }
    public static class Broken extends Low {
        public Broken() { throw new IllegalStateException("broken"); }
    }

    static class Builder implements AnnotationBuilder {
        public AnnotationInfo build() { return null; }
        public AnnotationBuilder member(String name, AnnotationMember v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, boolean v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, boolean[] v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, byte v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, byte[] v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, short v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, short[] v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, int v) {
            System.out.println(name + "=" + v);
            return this;
        }
        public AnnotationBuilder member(String name, int[] v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, long v) {
            System.out.println(name + "=" + v);
            return this;
        }
        public AnnotationBuilder member(String name, long[] v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, float v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, float[] v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, double v) {
            System.out.println(name + "=" + v);
            return this;
        }
        public AnnotationBuilder member(String name, double[] v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, char v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, char[] v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, String v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, String[] v) {
            System.out.println(name + "=" + v[0]);
            return this;
        }
        public AnnotationBuilder member(String name, Enum<?> v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, Enum<?>[] v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, Class<? extends Enum<?>> v, String extra) {
            System.out.println(name + "=" + extra);
            return this;
        }
        public AnnotationBuilder member(String name, Class<? extends Enum<?>> v, String[] extra) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, ClassInfo v, String extra) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, ClassInfo v, String[] extra) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, Class<?> v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, Class<?>[] v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, ClassInfo v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, ClassInfo[] v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, Type v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, Type[] v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, AnnotationInfo v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, AnnotationInfo[] v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, Annotation v) {
            throw new AssertionError();
        }
        public AnnotationBuilder member(String name, Annotation[] v) {
            throw new AssertionError();
        }
    }

    public static void main(String[] args) {
        try { BuildServicesResolver.setBuildServices(null); throw new AssertionError(); }
        catch (IllegalArgumentException expected) { System.out.println(expected.getMessage()); }
        try {
            AnnotationBuilder.of(Deprecated.class).value(5).value(7L).value(1.5)
                    .value(new String[]{"hello"}).value(Thread.State.class, "NEW");
        } catch (IllegalStateException ex) {
            System.out.println(ex.getCause() == null ? ex.getMessage() : ex.getCause().getClass().getName());
        }
        BuildServicesResolver.setBuildServices(new Low());
        AnnotationBuilder.of(Deprecated.class).value(11);
        AnnotationBuilder.of((ClassInfo)null).value(12);
    }
}
