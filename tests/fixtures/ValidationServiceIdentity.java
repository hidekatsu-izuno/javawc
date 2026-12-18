import jakarta.validation.*;
public class ValidationServiceIdentity {
  public static void main(String[] args) {
    var c=Validation.byDefaultProvider().configure();
    var d=Validation.byDefaultProvider().configure();
    System.out.println(c.getDefaultClockProvider()==c.getDefaultClockProvider());
    System.out.println(c.getDefaultParameterNameProvider()==c.getDefaultParameterNameProvider());
    System.out.println(c.getDefaultConstraintValidatorFactory()==c.getDefaultConstraintValidatorFactory());
    System.out.println(c.getDefaultClockProvider()==d.getDefaultClockProvider());
    System.out.println(c.getDefaultParameterNameProvider()==d.getDefaultParameterNameProvider());
    System.out.println(c.getDefaultConstraintValidatorFactory()==d.getDefaultConstraintValidatorFactory());
    try(var f=c.buildValidatorFactory();var g=c.buildValidatorFactory()) {
      System.out.println(f.getClockProvider()==f.getClockProvider());
      System.out.println(f.getParameterNameProvider()==f.getParameterNameProvider());
      System.out.println(f.getConstraintValidatorFactory()==f.getConstraintValidatorFactory());
      System.out.println(c.getDefaultClockProvider()==f.getClockProvider());
      System.out.println(c.getDefaultParameterNameProvider()==f.getParameterNameProvider());
      System.out.println(c.getDefaultConstraintValidatorFactory()==f.getConstraintValidatorFactory());
      System.out.println(f.getClockProvider()==g.getClockProvider());
      System.out.println(f.getParameterNameProvider()==g.getParameterNameProvider());
      System.out.println(f.getConstraintValidatorFactory()==g.getConstraintValidatorFactory());
    }
  }
}
