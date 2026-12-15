use cad_values::Vec3;
use solidcraft_kernel_solidcore::{box_solid,cylinder,boolean,BoolOp,PointClass};
fn main() {
 let plate=box_solid(Vec3::new(-50.,-30.,0.),Vec3::new(50.,30.,6.)).unwrap();
 let full=cylinder(Vec3::new(40.,0.,-1.),Vec3::new(0.,0.,1.),3.,8.).unwrap();
 let blind=cylinder(Vec3::new(40.,0.,3.),Vec3::new(0.,0.,1.),3.,4.).unwrap();
 let through=boolean(&plate,&full,BoolOp::Cut).unwrap().unwrap();
 let blocked=boolean(&plate,&blind,BoolOp::Cut).unwrap().unwrap();
 let top=Vec3::new(40.,0.,0.); let bottom=Vec3::new(40.,0.,6.);let mid=Vec3::new(40.,0.,3.);
 let proof=|body:&solidcraft_kernel_solidcore::Body| matches!(body.classify_point(mid),Ok(PointClass::Outside)) && body.faces_clear_of_cylinder(top,bottom,2.996,0.002);
 assert!(proof(&through),"valid through hole was not proven");
 assert!(!proof(&blocked),"blind hole was incorrectly accepted");
 let centre=cylinder(Vec3::new(0.,0.,-1.),Vec3::new(0.,0.,1.),8.,8.).unwrap();
 let left=cylinder(Vec3::new(-40.,0.,-1.),Vec3::new(0.,0.,1.),3.,8.).unwrap();
 let surprise=cylinder(Vec3::new(20.,20.,3.),Vec3::new(0.,0.,1.),3.,4.).unwrap();
 let build=|right:&solidcraft_kernel_solidcore::Body| {
   let p=boolean(&plate,&centre,BoolOp::Cut).unwrap().unwrap();
   let p=boolean(&p,&left,BoolOp::Cut).unwrap().unwrap();
   boolean(&p,right,BoolOp::Cut).unwrap().unwrap()
 };
 let good=build(&full);
 let bad=boolean(&build(&blind),&surprise,BoolOp::Cut).unwrap().unwrap();
 assert!(proof(&good),"multi-hole through plate was not proven");
 for (x,r) in [(0.,8.),(-40.,3.)] {
   let epsilon=0.001*(1.+r);
   assert!(matches!(good.classify_point(Vec3::new(x,0.,3.)),Ok(PointClass::Outside)));
   assert!(good.faces_clear_of_cylinder(Vec3::new(x,0.,0.),Vec3::new(x,0.,6.),r-epsilon,epsilon/2.),"multi-hole core at x={x} was not proven");
 }
 assert!(!proof(&bad),"compensated blind hole was incorrectly accepted");
 println!("valid single and multi-hole cores proven; blind and compensated blind holes refused");
}
