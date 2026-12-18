import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.executable.ExecutableValidator;
import jakarta.validation.constraintvalidation.*;
import java.lang.annotation.*;
import java.lang.reflect.*;
import java.util.*;

public class ValidationExecutableProbe {
    interface More {}
    @GroupSequence({DefaultGroup.class,More.class}) interface Ordered {}
    interface DefaultGroup extends jakarta.validation.groups.Default {}
    @Target(ElementType.METHOD) @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=PairCheck.class)
    public @interface Pair {
        String message() default "pair";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    @SupportedValidationTarget(ValidationTarget.PARAMETERS)
    public static class PairCheck implements ConstraintValidator<Pair,Object[]> {
        public boolean isValid(Object[] values,ConstraintValidatorContext ctx) {
            if(values[0]!=values[1]) return true;
            ctx.buildConstraintViolationWithTemplate("second").addParameterNode(1).addConstraintViolation();
            return false;
        }
    }
    static class Child { @NotNull String label; }
    static class Form {
        @Valid public Form(@Positive int amount) {}
        @NotBlank String field="";
        @NotBlank @Size(min=4,groups=More.class)
        public String send(@NotBlank String title,@Positive int count,@Valid Child child,List<@NotNull String> codes){throw new AssertionError();}
        @Positive public long send(@Min(1) long n){throw new AssertionError();}
        @Pair public void pair(String a,String b){throw new AssertionError();}
        @Valid public Child load(){throw new AssertionError();}
        public void free() {throw new AssertionError();}
    }
    static void show(Set<? extends ConstraintViolation<?>> violations,Object root,Object[] parameters,Object result) {
        List<String> rows=new ArrayList<>();
        for(ConstraintViolation<?> v:violations) {
            String s=v.getPropertyPath()+" "+v.getMessage()+" "+v.getConstraintDescriptor().getAnnotation().annotationType().getSimpleName()+
                " "+(v.getRootBean()==root)+" "+v.getRootBeanClass().getSimpleName()+" "+
                (v.getLeafBean()==null?"-":v.getLeafBean().getClass().getSimpleName())+" "+
                (v.getExecutableParameters()==parameters)+" "+(v.getExecutableReturnValue()==result);
            for(Path.Node n:v.getPropertyPath()){
                s+=" | "+n.getKind()+":"+n.getName()+":"+n;
                if(n.getKind()==ElementKind.PARAMETER) s+=":"+n.as(Path.ParameterNode.class).getParameterIndex();
                if(n.getKind()==ElementKind.METHOD) s+=":"+n.as(Path.MethodNode.class).getParameterTypes();
                if(n.getKind()==ElementKind.CONSTRUCTOR) s+=":"+n.as(Path.ConstructorNode.class).getParameterTypes();
                if(n.getKind()==ElementKind.RETURN_VALUE) n.as(Path.ReturnValueNode.class);
                if(n.getKind()==ElementKind.CROSS_PARAMETER) n.as(Path.CrossParameterNode.class);
            }
            rows.add(s);
        }
        Collections.sort(rows);
        System.out.println(rows.size());
        for(String s:rows) System.out.println(s);
    }
    public static void main(String[] args) throws Exception {
        try(ValidatorFactory f=Validation.buildDefaultValidatorFactory()) {
            ExecutableValidator v=f.getValidator().forExecutables();
            Form form=new Form(1);
            Constructor<Form> ctor=Form.class.getConstructor(int.class);
            Object[] values={0};
            show(v.validateConstructorParameters(ctor,values),null,values,null);
            show(v.validateConstructorReturnValue(ctor,form),null,null,form);
            Method m=Form.class.getMethod("send",String.class,int.class,Child.class,List.class);
            values=new Object[]{" ",0,new Child(),Arrays.asList("ok",null)};
            show(v.validateParameters(form,m,values),form,values,null);
            show(v.validateReturnValue(form,m,""),form,null,"");
            show(v.validateReturnValue(form,m,"X",Ordered.class),form,null,"X");
            show(v.validateReturnValue(form,m,"",Ordered.class),form,null,"");
            Method single=Form.class.getMethod("send",long.class);
            values=new Object[]{-2L};
            show(v.validateParameters(form,single,values),form,values,null);
            values=new Object[]{"same","same"};
            show(v.validateParameters(form,Form.class.getMethod("pair",String.class,String.class),values),form,values,null);
            Child result=new Child();
            show(v.validateReturnValue(form,Form.class.getMethod("load"),result),form,null,result);
            show(v.validateParameters(form,Form.class.getMethod("free"),new Object[0]),form,null,null);
            try {v.validateParameters(form,m,new Object[0]);} catch(IllegalArgumentException e){System.out.println("arity");}
            try {v.validateParameters(form,single,new Object[]{"x"});} catch(IllegalArgumentException e){System.out.println("type");}
            try {v.validateParameters(null,m,values);} catch(IllegalArgumentException e){System.out.println("null");}
        }
    }
}
