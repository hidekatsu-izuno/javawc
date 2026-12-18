import java.lang.reflect.*;
import java.util.*;
import javax.management.openmbean.*;

public class JmxOpenSignaturesProbe {
    public static void main(String[] args) throws Exception {
        for (Class<?> api : new Class<?>[]{OpenType.class, SimpleType.class, ArrayType.class,
                CompositeType.class, TabularType.class, TabularDataSupport.class}) {
            System.out.println(api.getSimpleName() + Arrays.toString(api.getTypeParameters())
                    + " " + api.getGenericSuperclass().getTypeName());
            for (Type parent : api.getGenericInterfaces()) System.out.println(parent.getTypeName());
        }
        System.out.println(SimpleType.class.getField("STRING").getGenericType().getTypeName());
        System.out.println(OpenType.class.getField("ALLOWED_CLASSNAMES_LIST").getGenericType().getTypeName());
        for (Method method : new Method[]{
                ArrayType.class.getMethod("getPrimitiveArrayType", Class.class),
                ArrayType.class.getMethod("getArrayType", OpenType.class),
                CompositeType.class.getMethod("getType", String.class),
                TabularDataSupport.class.getMethod("entrySet"),
                OpenMBeanParameterInfo.class.getMethod("getLegalValues"),
                OpenMBeanOperationInfo.class.getMethod("getReturnOpenType")}) {
            System.out.println(method.getName() + Arrays.toString(method.getGenericParameterTypes())
                    + " " + method.getGenericReturnType().getTypeName());
        }
    }
}
