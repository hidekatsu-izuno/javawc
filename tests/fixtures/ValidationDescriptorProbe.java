import jakarta.validation.*;
import jakarta.validation.constraints.*;
import jakarta.validation.metadata.*;
import jakarta.validation.valueextraction.Unwrapping;
import java.lang.annotation.*;
import java.util.*;

public class ValidationDescriptorProbe {
    interface Mark extends Payload {}
    interface Extra {}
    @Constraint(validatedBy=Check.class)
    @ReportAsSingleViolation
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.FIELD)
    @Size(min=2)
    @NotBlank
    public @interface Label {
        @OverridesAttribute(constraint=Size.class) int min() default 4;
        String message() default "label";
        Class<?>[] groups() default {};
        Class<? extends Payload>[] payload() default {};
    }
    public static class Check implements ConstraintValidator<Label,String> {
        public boolean isValid(String value, ConstraintValidatorContext context) { return true; }
    }
    @Label(min=5, groups=Extra.class, payload=Mark.class) String label=" ";
    @NotNull(payload=Unwrapping.Unwrap.class) Optional<String> optional=Optional.empty();
    @Size(min=2,max=5) String text="";
    static String names(Collection<?> c) {
        List<String> names=new ArrayList<>();
        for (Object o:c) names.add(((Class<?>)o).getName());
        Collections.sort(names);
        return names.toString();
    }
    static void add(ConstraintDescriptor<?> d,List<String> rows) {
        Map<String,Object> attrs=d.getAttributes();
        List<String> keys=new ArrayList<>(attrs.keySet());
        Collections.sort(keys);
        rows.add(d.getAnnotation().annotationType().getName()+" "+d.getMessageTemplate()+" "+
            names(d.getGroups())+" "+names(d.getPayload())+" "+d.getValidationAppliesTo()+
            " "+d.isReportAsSingleViolation()+" "+d.getValueUnwrapping()+" "+keys+" "+
            attrs.get("min")+" "+(d.getAnnotation() instanceof Label
                ? names(d.getConstraintValidatorClasses()) : "provider-specific"));
        for (ConstraintDescriptor<?> child:d.getComposingConstraints()) add(child,rows);
    }
    public static void main(String[] args) {
        try (ValidatorFactory factory = Validation.buildDefaultValidatorFactory()) {
            Validator v=factory.getValidator();
            List<String> rows=new ArrayList<>();
            ValidationDescriptorProbe form=new ValidationDescriptorProbe();
            for (ConstraintViolation<?> violation:v.validate(form, Extra.class, jakarta.validation.groups.Default.class)) {
                ConstraintDescriptor<?> d=violation.getConstraintDescriptor();
                if (d!=violation.getConstraintDescriptor()) throw new AssertionError("unstable descriptor");
                if (d.getAnnotation() instanceof Label label && label.min()!=5) throw new AssertionError();
                add(d,rows);
            }
            Collections.sort(rows);
            for(String row:rows) System.out.println(row);
        }
    }
}
