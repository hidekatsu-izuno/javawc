import java.lang.constant.ClassDesc;
import java.lang.constant.ConstantDescs;
import java.lang.constant.MethodTypeDesc;
import java.lang.invoke.MethodHandles;
import java.lang.reflect.Field;

import static java.lang.constant.ConstantDescs.*;

public class ConstantDescsProbe {
    public static void main(String[] args) throws Exception {
        ClassDesc[] fields = {
            CD_Object, CD_String, CD_Class,
            CD_Number, CD_Integer, CD_Long,
            CD_Float, CD_Double, CD_Short,
            CD_Byte, CD_Character, CD_Boolean,
            CD_Void, CD_Throwable, CD_Exception,
            CD_Enum, CD_VarHandle, CD_MethodHandles,
            CD_MethodHandles_Lookup, CD_MethodHandle, CD_MethodType,
            CD_CallSite, CD_Collection, CD_List,
            CD_Set, CD_Map, CD_ConstantDesc,
            CD_ClassDesc, CD_EnumDesc, CD_MethodTypeDesc,
            CD_MethodHandleDesc, CD_DirectMethodHandleDesc, CD_VarHandleDesc,
            CD_MethodHandleDesc_Kind, CD_DynamicConstantDesc, CD_DynamicCallSiteDesc,
            CD_ConstantBootstraps, CD_int, CD_long,
            CD_float, CD_double, CD_short,
            CD_byte, CD_char, CD_boolean,
            CD_void,
        };
        for (ClassDesc field : fields) {
            String text = field.descriptorString();
            ClassDesc parsed = ClassDesc.ofDescriptor(text);
            System.out.println(text + "/" + field.equals(parsed) + "/" + (field == parsed));
        }
        System.out.println(CD_String.resolveConstantDesc(MethodHandles.lookup()) == String.class);
        System.out.println(CD_int == int.class.describeConstable().get());
        System.out.println(CD_int == CD_int.arrayType().componentType());
        System.out.println(CD_long == MethodTypeDesc.ofDescriptor("(J)V").parameterType(0));
        System.out.println(CD_void == MethodTypeDesc.ofDescriptor("(J)V").returnType());
        System.out.println(CD_String == ClassDesc.of("java.lang.String"));
        MethodTypeDesc made = MethodTypeDesc.of(CD_Object, CD_String);
        MethodTypeDesc parsed = MethodTypeDesc.ofDescriptor("(Ljava/lang/String;)Ljava/lang/Object;");
        for (MethodTypeDesc d : new MethodTypeDesc[]{made, parsed,
                made.insertParameterTypes(1, CD_List), made.dropParameterTypes(0, 0),
                made.changeReturnType(CD_Object), made.changeParameterType(0, CD_String)}) {
            System.out.println((d.parameterType(0) == CD_String) + "/" + (d.returnType() == CD_Object)
                    + "/" + (d.parameterType(0) == d.parameterArray()[0])
                    + "/" + (d.returnType() == d.returnType()));
        }
        for (String name : new String[]{"CD_Object", "CD_int", "DEFAULT_NAME", "MTD_void",
                "INIT_NAME", "CLASS_INIT_NAME"}) {
            try {
                Field field = ConstantDescs.class.getField(name);
                Object value = field.get(null);
                System.out.println(name + "/" + field.getModifiers() + "/" + field.getType().getName()
                        + "/" + (value == field.get(null)) + "/" + value);
            } catch (NoSuchFieldException absent) {
                System.out.println("absent");
            }
        }
        System.out.println(CD_int == ConstantDescs.class.getField("CD_int").get(null));
    }
}
