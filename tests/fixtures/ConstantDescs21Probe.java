import java.lang.constant.MethodTypeDesc;
import java.lang.invoke.MethodType;
import static java.lang.constant.ConstantDescs.*;

public class ConstantDescs21Probe {
    public static void main(String[] args) {
        System.out.println(MTD_void.descriptorString());
        System.out.println(MTD_void == MethodTypeDesc.ofDescriptor("()V"));
        System.out.println(MTD_void == MethodTypeDesc.of(CD_void));
        System.out.println(MTD_void == MethodType.methodType(void.class).describeConstable().get());
        System.out.println(MTD_void.returnType() == CD_void);
    }
}
