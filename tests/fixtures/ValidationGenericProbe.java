import jakarta.validation.*;
import jakarta.validation.metadata.*;
import java.lang.reflect.*;
import java.util.*;

public class ValidationGenericProbe {
    static void show(Class<?> owner, String name, Class<?>... args) throws Exception {
        Method method=owner.getMethod(name,args);
        List<String> parameters=new ArrayList<>();
        for(Type t:method.getGenericParameterTypes()) parameters.add(t.getTypeName());
        System.out.println(name+" "+method.isVarArgs()+" "+parameters+" "+method.getGenericReturnType().getTypeName());
    }
    public static void main(String[] args) throws Exception {
        for(Class<?> owner:Arrays.asList(ConstraintDescriptor.class,ConstraintViolation.class))
            for(TypeVariable<?> v:owner.getTypeParameters())
                System.out.println(owner.getSimpleName()+" "+v.getName()+" "+v.getBounds()[0].getTypeName());
        show(ConstraintDescriptor.class,"getAnnotation");
        show(ConstraintDescriptor.class,"getConstraintValidatorClasses");
        show(ConstraintDescriptor.class,"getGroups");
        show(ConstraintDescriptor.class,"getAttributes");
        show(ConstraintDescriptor.class,"getPayload");
        show(ConstraintDescriptor.class,"getComposingConstraints");
        show(ConstraintViolation.class,"getRootBeanClass");
        show(ConstraintViolation.class,"getConstraintDescriptor");
        show(BeanDescriptor.class,"getConstrainedProperties");
        show(ElementDescriptor.ConstraintFinder.class,"unorderedAndMatchingGroups",Class[].class);
        show(ElementDescriptor.ConstraintFinder.class,"getConstraintDescriptors");
        show(Validator.class,"validate",Object.class,Class[].class);
        show(Validator.class,"validateProperty",Object.class,String.class,Class[].class);
        show(Validator.class,"validateValue",Class.class,String.class,Object.class,Class[].class);
        show(ParameterNameProvider.class,"getParameterNames",Method.class);
        show(ParameterNameProvider.class,"getParameterNames",Constructor.class);
    }
}
