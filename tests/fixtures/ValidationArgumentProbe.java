import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.executable.*;
import java.lang.reflect.*;

public class ValidationArgumentProbe {
    @NotNull String value;
    public void positive(@Positive int n) {}
    public void notNull(@NotNull int n) {}
    public void digits(@Digits(integer=2, fraction=0) int n) {}
    public void inactive(@Min(value=1,groups=java.io.Serializable.class) int n) {}
    @NotNull public String label() {throw new AssertionError();}
    public static void main(String[] args) throws Exception {
        try(ValidatorFactory factory=Validation.buildDefaultValidatorFactory()) {
            Validator validator=factory.getValidator();
            ExecutableValidator ev=validator.forExecutables();
            ValidationArgumentProbe bean=new ValidationArgumentProbe();
            Class<?> type=bean.getClass();
            for (String name:new String[]{"positive","notNull","digits","inactive"}) {
                Method m=type.getMethod(name,int.class);
                for (Object arg:new Object[]{null,(byte)2,(short)-1,'A',0,1L,"bad"}) {
                    String text=name+" "+arg+" ";
                    try {System.out.println(text+ev.validateParameters(bean,m,new Object[]{arg}).size());}
                    catch (IllegalArgumentException e) {System.out.println(text+"argument");}
                    catch (ValidationException e) {System.out.println(text+e.getClass()+" "+e.getCause().getClass());}
                }
            }
            System.out.println(validator.validateValue(ValidationArgumentProbe.class,"value",1).size());
            System.out.println(ev.validateReturnValue(bean,type.getMethod("label"),1).size());
        }
    }
}
