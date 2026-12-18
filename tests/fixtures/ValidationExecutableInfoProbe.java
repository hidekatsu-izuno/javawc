import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.constraintvalidation.*;
import java.lang.annotation.*;
import jakarta.validation.metadata.*;
import java.util.*;

public class ValidationExecutableInfoProbe {
    @Target(ElementType.METHOD)
    @Retention(RetentionPolicy.RUNTIME)
    @Constraint(validatedBy=OrderCheck.class)
    public @interface Ordered {
        String message() default "order";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    @SupportedValidationTarget(ValidationTarget.PARAMETERS)
    public static class OrderCheck implements ConstraintValidator<Ordered,Object[]> {
        public boolean isValid(Object[] values,ConstraintValidatorContext ctx) {throw new AssertionError();}
    }
    static class Form {
        @NotNull public Form(@Positive int count) {}
        public Form() {}
        @NotBlank public String getName() {throw new AssertionError();}
        @Size(min=1) public List<@NotNull String> convert(@NotBlank String user, @Valid List<@Positive Long> ids) {throw new AssertionError();}
        public void convert(@Min(1) long count) {}
        @Ordered public void order(int first,int last) {}
        public void ignore(int ignored) {}
        public static void excluded(@Min(1) long n) {}
    }
    static String rules(ElementDescriptor d) {
        List<String> names=new ArrayList<>();
        for(ConstraintDescriptor<?> c:d.getConstraintDescriptors()) names.add(c.getAnnotation().annotationType().getSimpleName());
        Collections.sort(names);
        return d.getElementClass()+" "+d.hasConstraints()+" "+names;
    }
    static void container(ContainerDescriptor d) {
        for(ContainerElementTypeDescriptor e:d.getConstrainedContainerElementTypes())
            System.out.println("element "+e.getTypeArgumentIndex()+" "+rules(e));
    }
    static void show(ExecutableDescriptor d) {
        System.out.println(d.getName()+" "+d.getElementClass()+" "+d.hasConstrainedParameters()+" "+d.hasConstrainedReturnValue());
        System.out.println("executable "+d.hasConstraints()+" "+d.getConstraintDescriptors().size()+" "+d.findConstraints().hasConstraints());
        for(ParameterDescriptor p:d.getParameterDescriptors()){
            System.out.println(p.getIndex()+" "+p.getName()+" "+rules(p)+" "+p.isCascaded());
            container(p);
        }
        ReturnValueDescriptor r=d.getReturnValueDescriptor();
        System.out.println("return "+rules(r)+" "+r.isCascaded());
        container(r);
        System.out.println("cross "+rules(d.getCrossParameterDescriptor()));
    }
    public static void main(String[] args) {
        try(ValidatorFactory f=Validation.buildDefaultValidatorFactory()) {
            BeanDescriptor bean=f.getValidator().getConstraintsForClass(Form.class);
            System.out.println(bean.getConstrainedMethods(MethodType.GETTER).size()+" "+
                bean.getConstrainedMethods(MethodType.NON_GETTER).size()+" "+
                bean.getConstrainedMethods(MethodType.GETTER, MethodType.NON_GETTER).size()+" "+
                bean.getConstrainedConstructors().size());
            System.out.println((bean.getConstraintsForConstructor()==null)+" "+
                (bean.getConstraintsForMethod("convert",int.class)==null)+" "+
                (bean.getConstraintsForMethod("ignore",int.class)==null)+" "+
                (bean.getConstraintsForMethod("excluded",long.class)==null));
            show(bean.getConstraintsForConstructor(int.class));
            show(bean.getConstraintsForMethod("getName"));
            show(bean.getConstraintsForMethod("convert",String.class,List.class));
            show(bean.getConstraintsForMethod("convert",long.class));
            show(bean.getConstraintsForMethod("order",int.class,int.class));
        }
    }
}
