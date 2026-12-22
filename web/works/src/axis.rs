//! One moving part on FrankenSim's articulated-body solver (`fs-mbd`): a link on a sliding or
//! turning joint, with everything geared to it carried as reflected inertia.

use crate::Fault;
use engine::fs_ga::{Mat3, Se3, Vec3, Wrench};
use engine::fs_mbd::articulated::{
    ArticulatedModel, BaseState, JointDynamicsParams, JointModel, Link, SpatialInertia,
    forward_dynamics,
};

pub const GRAVITY: f64 = 9.806_65;
/// The solver's step. The page asks for a frame's worth of time and gets as many of these as fit.
pub const STEP: f64 = 5.0e-4;

pub enum Along {
    /// Slides along +y, against gravity.
    Slide,
    /// Slides along +z, on the level.
    Level,
    /// Turns about +x.
    Turn,
}

pub struct Axis {
    model: ArticulatedModel,
    pub at: f64,
    pub speed: f64,
}

impl Axis {
    /// A part of `mass` whose moment of inertia about the joint's axis is `inertia`.
    pub fn new(name: &str, along: &Along, mass: f64, inertia: f64) -> Result<Self, Fault> {
        let joint = match along {
            Along::Slide => JointModel::prismatic(Vec3::new(0.0, 1.0, 0.0), None)?,
            Along::Level => JointModel::prismatic(Vec3::new(0.0, 0.0, 1.0), None)?,
            Along::Turn => JointModel::revolute(Vec3::new(1.0, 0.0, 0.0), None)?,
        };
        let i = Mat3 {
            m: [inertia, 0.0, 0.0, 0.0, inertia, 0.0, 0.0, 0.0, inertia],
        };
        let body = SpatialInertia::new(mass, Vec3::new(0.0, 0.0, 0.0), i)?;
        let model =
            ArticulatedModel::new(vec![Link::new(name, None, Se3::identity(), joint, body)])?;
        Ok(Self {
            model,
            at: 0.0,
            speed: 0.0,
        })
    }

    /// Acceleration under a generalized force, with gravity on the part itself, when gearing makes
    /// `reflected` more inertia ride on the joint.
    pub fn acceleration(&mut self, force: f64, reflected: f64) -> Result<f64, Fault> {
        self.model
            .set_link_joint_dynamics(0, JointDynamicsParams::ZERO.with_armature(reflected)?)?;
        let out = forward_dynamics(
            &self.model,
            BaseState::stationary(Se3::identity()),
            &[self.at],
            &[self.speed],
            &[force],
            Vec3::new(0.0, -GRAVITY, 0.0),
            &[Wrench::new(
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.0, 0.0, 0.0),
            )],
        )?;
        out.generalized_acceleration
            .first()
            .copied()
            .ok_or_else(|| Fault::new("the solver returned no acceleration"))
    }

    /// Semi-implicit Euler, with dry friction that can hold the part still: `grip` is the largest
    /// friction force. A part that would be carried through rest by friction alone stops.
    pub fn advance(&mut self, force: f64, grip: f64, reflected: f64, dt: f64) -> Result<(), Fault> {
        let free = self.acceleration(force, reflected)?;
        // What one unit of generalized force does to the speed over the step.
        let give = (self.acceleration(force + 1.0, reflected)? - free) * dt;
        let coasting = self.speed + free * dt;
        let stop = grip * give;
        self.speed = if coasting.abs() <= stop {
            0.0
        } else {
            coasting - stop * coasting.signum()
        };
        self.at += self.speed * dt;
        Ok(())
    }
}
