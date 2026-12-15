import java.lang.constant.*;
import java.lang.invoke.MethodHandles;
import static java.lang.constant.ConstantDescs.*;

public class ConstantBootstrapFieldsProbe {
    static void handle(DirectMethodHandleDesc h) {
        System.out.println(h);
        System.out.println(h.methodName() + "/" + h.owner().descriptorString() + "/" +
                h.refKind() + "/" + h.isOwnerInterface() + "/" + h.lookupDescriptor());
        MethodTypeDesc mt = h.invocationType();
        System.out.println(mt.descriptorString() + "/" + (mt == h.invocationType()) + "/" +
                (mt.parameterType(0) == CD_MethodHandles_Lookup) + "/" + mt.returnType().descriptorString());
        for (int i = 0; i < mt.parameterCount(); i++) {
            System.out.println(mt.parameterType(i).descriptorString());
        }
    }

    static void dynamic(DynamicConstantDesc<?> d) throws Exception {
        System.out.println(d);
        System.out.println(d.constantName() + "/" + d.constantType().descriptorString() + "/" +
                (d.bootstrapMethod() == BSM_GET_STATIC_FINAL) + "/" + d.bootstrapArgsList());
        ConstantDesc[] args = d.bootstrapArgs();
        if (args.length != 0) {
            args[0] = CD_Object;
            System.out.println(d.bootstrapArgs()[0] == CD_Boolean);
            try {
                d.bootstrapArgsList().clear();
                throw new AssertionError();
            } catch (UnsupportedOperationException expected) {
                System.out.println("unmodifiable");
            }
        }
        System.out.println(d.resolveConstantDesc(MethodHandles.lookup()));
        try {
            d.resolveConstantDesc(null);
            throw new AssertionError();
        } catch (BootstrapMethodError e) {
            System.out.println(e.getMessage());
            System.out.println(e.getCause());
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(ConstantDescs.class.getFields().length);
        handle(BSM_PRIMITIVE_CLASS);
        handle(BSM_ENUM_CONSTANT);
        handle(BSM_NULL_CONSTANT);
        handle(BSM_GET_STATIC_FINAL);
        handle(BSM_VARHANDLE_FIELD);
        handle(BSM_VARHANDLE_STATIC_FIELD);
        handle(BSM_VARHANDLE_ARRAY);
        handle(BSM_INVOKE);
        handle(BSM_EXPLICIT_CAST);
        for (String name : new String[]{"BSM_CLASS_DATA", "BSM_CLASS_DATA_AT"}) {
            try {
                handle((DirectMethodHandleDesc) ConstantDescs.class.getField(name).get(null));
            } catch (NoSuchFieldException absent) {
                System.out.println("absent");
            }
        }
        dynamic((DynamicConstantDesc<?>) NULL);
        dynamic(TRUE);
        dynamic(FALSE);
        System.out.println(TRUE.resolveConstantDesc(MethodHandles.lookup()) == Boolean.TRUE);
        System.out.println(FALSE.resolveConstantDesc(MethodHandles.lookup()) == Boolean.FALSE);
        System.out.println(TRUE == ConstantDescs.class.getField("TRUE").get(null));
    }
}
