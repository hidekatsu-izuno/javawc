import java.lang.annotation.Annotation;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.reflect.Method;
import javax.management.DescriptorKey;
import javax.management.MBeanOperationInfo;

public class JmxAnnotationScopeProbe {
    @Retention(RetentionPolicy.RUNTIME)
    public @interface Unit {
        @DescriptorKey("unit") String value();
    }

    // This implementation can reach ordinary application code, but never
    // Method.getDeclaredAnnotations() or Method.getParameterAnnotations().
    static final class Decoy implements Annotation {
        public Class<? extends Annotation> annotationType() {
            throw new AssertionError("unexpected annotation");
        }
    }

    @Unit("out")
    public int measure(@Unit("in") int value) { return value; }

    public static void main(String[] args) throws Exception {
        Annotation decoy = new Decoy();
        System.out.println(decoy.getClass().getName());
        Method method = JmxAnnotationScopeProbe.class.getMethod("measure", int.class);
        MBeanOperationInfo info = new MBeanOperationInfo("measure", method);
        System.out.println(info.getDescriptor().getFieldValue("unit"));
        System.out.println(info.getSignature()[0].getDescriptor().getFieldValue("unit"));
    }
}
